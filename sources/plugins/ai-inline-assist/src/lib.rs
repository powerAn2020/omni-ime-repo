//! Opt-in async AI inline translation (`/tr`) and polishing (`/fix`) Wasm plugin (`omniime:plugin@1.2.0`).
//!
//! Disabled by default in `plugin.toml`; only sends the explicitly triggered command text
//! to a user-configured local Ollama or OpenAI-compatible endpoint via `host_api::http_post`.

// Generated component ABI glue from `wit_bindgen::generate!` takes >7 low-level args.
#![allow(clippy::too_many_arguments)]

wit_bindgen::generate!({
    path: "../../proto/wit/omniime-plugin.wit",
    world: "omniime-plugin",
});

use crate::omniime::plugin::host_api;
use serde::Deserialize;
use serde_json::json;

const PLUGIN_ID: &str = "org.omniime.ai-inline-assist";
const DEFAULT_OLLAMA_ENDPOINT: &str = "http://127.0.0.1:11434/api/generate";
const DEFAULT_MODEL: &str = "qwen2.5:7b";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssistAction {
    Translate,
    Fix,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct AiAssistConfig {
    pub endpoint: Option<String>,
    pub model: Option<String>,
    pub api_key: Option<String>,
    pub format: Option<String>,
}

struct AiInlineAssist;

impl Guest for AiInlineAssist {
    fn plugin_id() -> String {
        PLUGIN_ID.to_string()
    }

    fn provide_candidates(ctx: InputContext) -> Vec<Candidate> {
        if ctx.is_password_field {
            return Vec::new();
        }
        let Some((action, text)) = parse_explicit_command(&ctx.raw_input) else {
            return Vec::new();
        };

        let cfg = load_config_from_kv();
        let endpoint = cfg
            .endpoint
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_OLLAMA_ENDPOINT);
        let model = cfg
            .model
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_MODEL);

        let is_openai = is_openai_compatible(endpoint, cfg.format.as_deref());
        let body = build_request_body(&action, text, model, endpoint, is_openai);
        let mut headers = vec![("content-type".to_string(), "application/json".to_string())];
        if let Some(ref key) = cfg.api_key {
            let trimmed_key = key.trim();
            if !trimmed_key.is_empty() {
                headers.push(("authorization".to_string(), format!("Bearer {trimmed_key}")));
            }
        }

        // Privacy: never pass raw prompt/text/key to host_api::log.
        host_api::log(1, "ai-inline-assist dispatching explicit command");

        match host_api::http_post(endpoint, &headers, body.as_bytes()) {
            Ok(resp_bytes) => {
                let Ok(resp_str) = std::str::from_utf8(&resp_bytes) else {
                    return Vec::new();
                };
                let Some(answer) = parse_llm_response(resp_str) else {
                    return Vec::new();
                };
                let label = match action {
                    AssistAction::Translate => "AI 翻译",
                    AssistAction::Fix => "AI 润色",
                };
                vec![Candidate {
                    text: answer,
                    comment: Some(label.to_string()),
                    source_plugin: PLUGIN_ID.to_string(),
                    priority_boost: 90,
                    is_pending: false,
                }]
            }
            Err(_) => {
                host_api::log(2, "ai-inline-assist http_post failed");
                Vec::new()
            }
        }
    }

    fn filter_candidates(_ctx: InputContext, items: Vec<Candidate>) -> Vec<Candidate> {
        items
    }

    fn transform_clipboard(_entry: ClipboardEntry) -> Option<ClipboardEntry> {
        None
    }

    fn clipboard_action(_action_id: String, _entry: ClipboardEntry) -> ClipboardActionResult {
        ClipboardActionResult {
            success: false,
            updated_text: None,
            message: Some("ai-inline-assist does not provide clipboard actions".to_string()),
        }
    }
}

export!(AiInlineAssist);

fn load_config_from_kv() -> AiAssistConfig {
    let mut cfg = host_api::kv_get("config")
        .and_then(|bytes| serde_json::from_slice::<AiAssistConfig>(&bytes).ok())
        .unwrap_or_default();

    if cfg.endpoint.is_none() {
        cfg.endpoint = host_api::kv_get("endpoint").and_then(|b| String::from_utf8(b).ok());
    }
    if cfg.model.is_none() {
        cfg.model = host_api::kv_get("model").and_then(|b| String::from_utf8(b).ok());
    }
    if cfg.api_key.is_none() {
        cfg.api_key = host_api::kv_get("api_key").and_then(|b| String::from_utf8(b).ok());
    }
    if cfg.format.is_none() {
        cfg.format = host_api::kv_get("format").and_then(|b| String::from_utf8(b).ok());
    }
    cfg
}

/// Parses explicit `/tr <text>` or `/fix <text>` triggers. Returns `None` if text is empty.
pub fn parse_explicit_command(raw_input: &str) -> Option<(AssistAction, &str)> {
    let trimmed = raw_input.trim();
    if let Some(rest) = trimmed.strip_prefix("/tr ") {
        let body = rest.trim();
        if !body.is_empty() {
            return Some((AssistAction::Translate, body));
        }
    } else if let Some(rest) = trimmed.strip_prefix("/fix ") {
        let body = rest.trim();
        if !body.is_empty() {
            return Some((AssistAction::Fix, body));
        }
    }
    None
}

pub fn is_openai_compatible(endpoint: &str, format_override: Option<&str>) -> bool {
    if let Some(fmt) = format_override {
        if fmt.eq_ignore_ascii_case("openai") {
            return true;
        }
        if fmt.eq_ignore_ascii_case("ollama") {
            return false;
        }
    }
    endpoint.contains("/v1/chat/completions")
}

pub fn build_request_body(
    action: &AssistAction,
    text: &str,
    model: &str,
    endpoint: &str,
    is_openai: bool,
) -> String {
    let system_prompt = match action {
        AssistAction::Translate => {
            "You are a concise translator. If the input is Chinese, translate it to natural English. Otherwise translate it to natural Chinese. Output only the translation."
        }
        AssistAction::Fix => {
            "You are a concise writing assistant. Fix grammar, spelling, and phrasing while keeping the original language and meaning. Output only the revised text."
        }
    };

    if is_openai || endpoint.contains("/api/chat") {
        json!({
            "model": model,
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": text }
            ],
            "temperature": 0.3,
            "stream": false
        })
        .to_string()
    } else {
        json!({
            "model": model,
            "prompt": format!("{system_prompt}\n\n{text}"),
            "stream": false
        })
        .to_string()
    }
}

/// Extracts assistant reply from Ollama (`/api/generate`, `/api/chat`) or OpenAI (`/v1/chat/completions`) JSON.
pub fn parse_llm_response(raw_json: &str) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(raw_json).ok()?;

    // Ollama /api/generate -> { "response": "..." }
    if let Some(s) = val.get("response").and_then(|v| v.as_str()) {
        let cleaned = s.trim();
        if !cleaned.is_empty() {
            return Some(cleaned.to_string());
        }
    }

    // Ollama /api/chat -> { "message": { "content": "..." } }
    if let Some(s) = val
        .get("message")
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
    {
        let cleaned = s.trim();
        if !cleaned.is_empty() {
            return Some(cleaned.to_string());
        }
    }

    // OpenAI /v1/chat/completions -> { "choices": [{ "message": { "content": "..." } }] }
    if let Some(s) = val
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c0| c0.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
    {
        let cleaned = s.trim();
        if !cleaned.is_empty() {
            return Some(cleaned.to_string());
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_triggers_on_explicit_non_empty_tr_or_fix() {
        assert_eq!(
            parse_explicit_command("/tr 你好世界"),
            Some((AssistAction::Translate, "你好世界"))
        );
        assert_eq!(
            parse_explicit_command("/fix i has a apple"),
            Some((AssistAction::Fix, "i has a apple"))
        );
        assert_eq!(parse_explicit_command("/tr"), None);
        assert_eq!(parse_explicit_command("/tr   "), None);
        assert_eq!(parse_explicit_command("/fix"), None);
        assert_eq!(parse_explicit_command("hello world"), None);
    }

    #[test]
    fn parses_ollama_and_openai_responses() {
        assert_eq!(
            parse_llm_response(r#"{"response":"  Hello world\n"}"#).as_deref(),
            Some("Hello world")
        );
        assert_eq!(
            parse_llm_response(r#"{"message":{"content":"你好世界"}}"#).as_deref(),
            Some("你好世界")
        );
        assert_eq!(
            parse_llm_response(
                r#"{"choices":[{"message":{"role":"assistant","content":"Polished text."}}]}"#
            )
            .as_deref(),
            Some("Polished text.")
        );
    }
}
