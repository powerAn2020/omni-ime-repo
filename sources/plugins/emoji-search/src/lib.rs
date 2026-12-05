//! Offline Chinese semantic Emoji & kaomoji search Wasm plugin (`omniime:plugin@1.2.0`).

// Generated component ABI glue from `wit_bindgen::generate!` takes >7 low-level args.
#![allow(clippy::too_many_arguments)]

pub mod dict;

wit_bindgen::generate!({
    path: "../../proto/wit/omniime-plugin.wit",
    world: "omniime-plugin",
});

use dict::EMOJI_DICT;

const PLUGIN_ID: &str = "org.omniime.emoji-search";
const MAX_RESULTS: usize = 12;

struct EmojiSearch;

impl Guest for EmojiSearch {
    fn plugin_id() -> String {
        PLUGIN_ID.to_string()
    }

    fn provide_candidates(ctx: InputContext) -> Vec<Candidate> {
        if ctx.is_password_field {
            return Vec::new();
        }
        search_input(&ctx.raw_input)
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
            message: Some("emoji-search does not provide clipboard actions".to_string()),
        }
    }
}

export!(EmojiSearch);

/// Searches the offline dictionary for `/e [query]` or direct Chinese semantic keywords.
pub fn search_input(raw_input: &str) -> Vec<Candidate> {
    let trimmed = raw_input.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let (explicit_cmd, query) = if trimmed == "/e" {
        (true, "")
    } else if let Some(rest) = trimmed.strip_prefix("/e ") {
        (true, rest.trim())
    } else if trimmed.starts_with('/') || trimmed.starts_with('=') {
        return Vec::new();
    } else {
        (false, trimmed)
    };

    if explicit_cmd && query.is_empty() {
        return EMOJI_DICT
            .iter()
            .take(8)
            .enumerate()
            .map(|(idx, e)| Candidate {
                text: e.symbol.to_string(),
                comment: Some(format!("{} ({})", e.label, e.keywords.join(" / "))),
                source_plugin: PLUGIN_ID.to_string(),
                priority_boost: 80 - (idx as i32),
                is_pending: false,
            })
            .collect();
    }

    // For bare input (without `/e`), only match Chinese semantic queries to avoid hijacking English typing.
    if !explicit_cmd && !contains_cjk(query) {
        return Vec::new();
    }

    let query_lower = query.to_ascii_lowercase();
    let mut scored: Vec<(i32, usize)> = Vec::new();

    for (idx, entry) in EMOJI_DICT.iter().enumerate() {
        let mut best_score = 0i32;

        for kw in entry.keywords {
            if *kw == query {
                best_score = best_score.max(100);
            } else if kw.starts_with(query) {
                best_score = best_score.max(85);
            } else if kw.contains(query) || (contains_cjk(query) && query.contains(*kw)) {
                best_score = best_score.max(70);
            }
        }

        if explicit_cmd {
            for alias in entry.aliases {
                if *alias == query_lower {
                    best_score = best_score.max(95);
                } else if alias.starts_with(&query_lower) {
                    best_score = best_score.max(75);
                } else if alias.contains(&query_lower) {
                    best_score = best_score.max(60);
                }
            }
            if entry.label.contains(query) {
                best_score = best_score.max(75);
            }
        }

        if best_score > 0 {
            scored.push((best_score, idx));
        }
    }

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    let mut out = Vec::with_capacity(MAX_RESULTS);
    for (score, idx) in scored.into_iter().take(MAX_RESULTS) {
        let entry = &EMOJI_DICT[idx];
        out.push(Candidate {
            text: entry.symbol.to_string(),
            comment: Some(entry.label.to_string()),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: score,
            is_pending: false,
        });
    }
    out
}

fn contains_cjk(s: &str) -> bool {
    s.chars()
        .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c) || ('\u{3400}'..='\u{4DBF}').contains(&c))
}

#[cfg(test)]
mod tests {
    use super::search_input;

    #[test]
    fn finds_emojis_and_kaomoji_for_chinese_keywords_and_slash_e() {
        let happy = search_input("开心");
        assert!(happy.iter().any(|c| c.text == "😄"));
        assert!(happy.iter().any(|c| c.text == "ヾ(≧▽≦*)o"));

        let slash_happy = search_input("/e 开心");
        assert!(!slash_happy.is_empty());

        let yanwenzi = search_input("/e 颜文字");
        assert!(yanwenzi.iter().any(|c| c.text == "(╯°□°）╯︵ ┻━┻"));

        let alias = search_input("/e rocket");
        assert!(alias.iter().any(|c| c.text == "🚀"));

        let default_e = search_input("/e");
        assert_eq!(default_e.len(), 8);

        // Plain ASCII without `/e` must not hijack normal typing.
        assert!(search_input("nihao").is_empty());
    }
}
