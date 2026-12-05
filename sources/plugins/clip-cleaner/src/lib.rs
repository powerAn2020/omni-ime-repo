//! ClearURLs-style tracking parameter and share-fluff cleaner Wasm plugin (`omniime:plugin@1.2.0`).

wit_bindgen::generate!({
    path: "../../proto/wit/omniime-plugin.wit",
    world: "omniime-plugin",
});

use url::Url;

const PLUGIN_ID: &str = "org.omniime.clip-cleaner";

const TRACKING_EXACT_PARAMS: &[&str] = &[
    "spm_id_from",
    "spm",
    "vd_source",
    "fbclid",
    "gclid",
    "gclsrc",
    "dclid",
    "msclkid",
    "yclid",
    "igshid",
    "si",
    "mc_cid",
    "mc_eid",
    "_hsenc",
    "_hsmi",
    "ref_src",
    "ref_url",
    "share_source",
    "share_medium",
    "share_plat",
    "share_from",
    "share_tag",
    "share_session_id",
    "share_token",
    "xhsshare",
    "appuid",
    "apptime",
    "xsec_token",
    "xsec_source",
    "buvid",
    "from_spmid",
    "utparam",
    "abbucket",
    "bxsign",
    "tk",
];

struct ClipCleaner;

impl Guest for ClipCleaner {
    fn plugin_id() -> String {
        PLUGIN_ID.to_string()
    }

    fn provide_candidates(_ctx: InputContext) -> Vec<Candidate> {
        Vec::new()
    }

    fn filter_candidates(_ctx: InputContext, items: Vec<Candidate>) -> Vec<Candidate> {
        items
    }

    fn transform_clipboard(entry: ClipboardEntry) -> Option<ClipboardEntry> {
        if !entry.mime_type.starts_with("text/") {
            return None;
        }
        let raw_text = entry.text.as_deref()?;
        let cleaned = clean_clipboard_text(raw_text)?;
        Some(ClipboardEntry {
            mime_type: entry.mime_type,
            text: Some(cleaned),
            source_app: entry.source_app,
        })
    }

    fn clipboard_action(action_id: String, entry: ClipboardEntry) -> ClipboardActionResult {
        if !matches!(
            action_id.as_str(),
            "" | "clean" | "clean-url" | "extract-url" | "strip-tracking"
        ) {
            return ClipboardActionResult {
                success: false,
                updated_text: None,
                message: Some(format!("unsupported action: {action_id}")),
            };
        }

        let Some(raw_text) = entry.text.as_deref() else {
            return ClipboardActionResult {
                success: false,
                updated_text: None,
                message: Some("clipboard entry has no text".to_string()),
            };
        };

        match clean_clipboard_text(raw_text) {
            Some(cleaned) => ClipboardActionResult {
                success: true,
                updated_text: Some(cleaned),
                message: Some("cleaned tracking parameters and share fluff".to_string()),
            },
            None => ClipboardActionResult {
                success: true,
                updated_text: None,
                message: Some("clipboard text is already clean".to_string()),
            },
        }
    }
}

export!(ClipCleaner);

/// Cleans marketing share fluff (Bilibili, Xiaohongshu, Taobao, Zhihu) and tracking query parameters.
/// Returns `Some(cleaned)` only if the text was modified, or `None` if already clean.
pub fn clean_clipboard_text(input: &str) -> Option<String> {
    let urls = find_http_urls(input);
    if urls.is_empty() {
        return None;
    }

    if is_marketing_share_fluff(input, &urls) {
        let cleaned_urls: Vec<String> = urls.iter().map(|u| clean_single_url(u.raw)).collect();
        let joined = cleaned_urls.join("\n");
        if joined != input {
            return Some(joined);
        }
        return None;
    }

    // Regular text containing URLs: clean tracking parameters in-place without stripping surrounding prose.
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    let mut changed = false;

    for span in urls {
        out.push_str(&input[cursor..span.start]);
        let cleaned = clean_single_url(span.raw);
        if cleaned != span.raw {
            changed = true;
        }
        out.push_str(&cleaned);
        cursor = span.end;
    }
    out.push_str(&input[cursor..]);

    if changed {
        Some(out)
    } else {
        None
    }
}

struct UrlSpan<'a> {
    start: usize,
    end: usize,
    raw: &'a str,
}

fn find_http_urls(input: &str) -> Vec<UrlSpan<'_>> {
    let mut spans = Vec::new();
    let mut idx = 0;

    while idx < input.len() {
        let rest = &input[idx..];
        let next_http = rest.find("http://");
        let next_https = rest.find("https://");
        let rel = match (next_http, next_https) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => break,
        };
        let start = idx + rel;
        let tail = &input[start..];
        let mut end = start + tail.len();

        for (offset, ch) in tail.char_indices() {
            if ch.is_whitespace()
                || matches!(
                    ch,
                    '<' | '>'
                        | '"'
                        | '\''
                        | '`'
                        | '「'
                        | '」'
                        | '【'
                        | '】'
                        | '，'
                        | '。'
                        | '！'
                        | '？'
                        | '）'
                        | '（'
                        | '、'
                )
            {
                end = start + offset;
                break;
            }
        }

        // Trim common trailing ASCII punctuation that is not part of a URL.
        while end > start {
            let last = input[start..end].chars().next_back();
            if matches!(last, Some('.' | ',' | ';' | ')' | ']' | '!' | '?')) {
                if let Some(ch) = last {
                    end -= ch.len_utf8();
                }
            } else {
                break;
            }
        }

        if end > start + "http://".len() {
            spans.push(UrlSpan {
                start,
                end,
                raw: &input[start..end],
            });
        }
        idx = end.max(start + 1);
    }

    spans
}

fn is_marketing_share_fluff(input: &str, urls: &[UrlSpan<'_>]) -> bool {
    if urls.is_empty() {
        return false;
    }
    // Single plain URL with whitespace doesn't count as fluff unless there's surrounding text.
    let total_url_len: usize = urls.iter().map(|u| u.raw.len()).sum();
    if input.trim().len() <= total_url_len {
        return false;
    }

    let fluff_markers = [
        "【淘宝】",
        "点击链接直接打开",
        "淘宝搜索直接打开",
        "复制本条信息",
        "打开【小红书】",
        "小红书",
        "xhslink.com",
        "哔哩哔哩",
        "b23.tv",
        "bilibili.com",
        "- 知乎",
        "zhihu.com",
        "m.tb.cn",
    ];

    let has_known_marker = fluff_markers.iter().any(|m| input.contains(m));
    if !has_known_marker {
        return false;
    }

    // For Bilibili/Zhihu/Taobao/Xiaohongshu share text, confirm there is typical share framing
    // (brackets, title suffix, or CTA text) alongside the URL.
    input.contains('【')
        || input.contains('】')
        || input.contains(" - 知乎")
        || input.contains("点击链接直接打开")
        || input.contains("复制本条信息")
        || input.contains("xhslink.com")
        || input.contains("m.tb.cn")
        || input.contains("b23.tv")
}

fn clean_single_url(raw: &str) -> String {
    let Ok(mut parsed) = Url::parse(raw) else {
        return raw.to_string();
    };

    let kept: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| !is_tracking_param(k))
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();

    if kept.is_empty() {
        parsed.set_query(None);
    } else {
        let mut ser = parsed.query_pairs_mut();
        ser.clear();
        for (k, v) in &kept {
            ser.append_pair(k, v);
        }
    }

    parsed.into()
}

fn is_tracking_param(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower.starts_with("utm_") || TRACKING_EXACT_PARAMS.iter().any(|p| *p == lower)
}

#[cfg(test)]
mod tests {
    use super::clean_clipboard_text;

    #[test]
    fn cleans_bilibili_share_and_tracking_params() {
        let raw = "【超硬核 Rust 教程-哔哩哔哩】 https://www.bilibili.com/video/BV1xx411c7mD/?p=2&spm_id_from=333.337.search-card.all.click&vd_source=deadbeef";
        let cleaned = clean_clipboard_text(raw).expect("should clean bilibili share");
        assert_eq!(cleaned, "https://www.bilibili.com/video/BV1xx411c7mD/?p=2");
    }

    #[test]
    fn cleans_xiaohongshu_taobao_and_zhihu_fluff() {
        let xhs = "98 必看效率工具 复制本条信息，打开【小红书】查看精彩内容！ https://www.xiaohongshu.com/explore/65abc?xhsshare=CopyLink&appuid=123&apptime=999";
        assert_eq!(
            clean_clipboard_text(xhs).as_deref(),
            Some("https://www.xiaohongshu.com/explore/65abc")
        );

        let tb = "【淘宝】https://m.tb.cn/h.5abc?tk=XYZ123&id=42 CZ0001 「机械键盘」\n点击链接直接打开 或者 淘宝搜索直接打开";
        assert_eq!(
            clean_clipboard_text(tb).as_deref(),
            Some("https://m.tb.cn/h.5abc?id=42")
        );

        let zhihu = "如何评价 Rust？ - 知乎\nhttps://www.zhihu.com/question/12345/answer/67890?utm_psn=123&utm_source=wechat_session";
        assert_eq!(
            clean_clipboard_text(zhihu).as_deref(),
            Some("https://www.zhihu.com/question/12345/answer/67890")
        );
    }

    #[test]
    fn preserves_prose_and_cleans_general_tracking_params() {
        let raw = "See https://example.com/docs?page=3&utm_source=x&fbclid=abc&gclid=xyz for info.";
        let cleaned = clean_clipboard_text(raw).expect("should strip utm/fbclid/gclid");
        assert_eq!(cleaned, "See https://example.com/docs?page=3 for info.");

        let already_clean = "https://example.com/docs?page=3";
        assert!(clean_clipboard_text(already_clean).is_none());
    }
}
