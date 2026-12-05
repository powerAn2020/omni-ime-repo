//! Command Palette developer toolkit Wasm plugin (`omniime:plugin@1.2.0`).
//!
//! Supports `/ts`, `/uuid`, `/pwd`, `rq` (date + Chinese lunar), and automatic
//! decoding of 10-digit / 13-digit Unix timestamps found in `recent_clipboard_preview`.

// Generated component ABI glue from `wit_bindgen::generate!` takes >7 low-level args.
#![allow(clippy::too_many_arguments)]

pub mod lunar;

wit_bindgen::generate!({
    path: "../../proto/wit/omniime-plugin.wit",
    world: "omniime-plugin",
});

use std::time::{SystemTime, UNIX_EPOCH};

use lunar::{solar_to_lunar, CivilDateTime};

const PLUGIN_ID: &str = "org.omniime.dev-toolkit";
const CST_OFFSET_SECS: i64 = 8 * 3600;
const DEFAULT_PWD_LEN: usize = 16;
const MIN_PWD_LEN: usize = 8;
const MAX_PWD_LEN: usize = 64;

const UPPER_CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
const LOWER_CHARS: &[u8] = b"abcdefghijkmnopqrstuvwxyz";
const DIGIT_CHARS: &[u8] = b"23456789";
const SYMBOL_CHARS: &[u8] = b"!@#$%^&*-_=+?";
const ALL_STRONG_CHARS: &[u8] =
    b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*-_=+?";
const ALL_ALNUM_CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

struct DevToolkit;

impl Guest for DevToolkit {
    fn plugin_id() -> String {
        PLUGIN_ID.to_string()
    }

    fn provide_candidates(ctx: InputContext) -> Vec<Candidate> {
        if ctx.is_password_field {
            return Vec::new();
        }
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let mut entropy = [0u8; 256];
        let _ = getrandom::fill(&mut entropy);
        generate_candidates(
            &ctx.raw_input,
            ctx.recent_clipboard_preview.as_deref(),
            now_ms,
            &entropy,
        )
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
            message: Some("dev-toolkit does not provide clipboard actions".to_string()),
        }
    }
}

export!(DevToolkit);

fn append_ts_candidates(
    out: &mut Vec<Candidate>,
    arg: &str,
    clip_decoded: &[Candidate],
    now_ms: u64,
    hint_prefix: Option<&str>,
) {
    if let Some(ts) = extract_unix_timestamp(arg) {
        out.extend(build_decoded_timestamp_candidates(ts, 105));
        return;
    }
    let now_secs = now_ms / 1000;
    let cst = CivilDateTime::from_unix_ms(now_ms as i64, CST_OFFSET_SECS);
    let utc = CivilDateTime::from_unix_ms(now_ms as i64, 0);
    let prefix = hint_prefix.unwrap_or("");
    out.push(Candidate {
        text: now_secs.to_string(),
        comment: Some(format!(
            "{prefix}Unix 时间戳 (秒) | {} +08:00",
            cst.format_ymdhms()
        )),
        source_plugin: PLUGIN_ID.to_string(),
        priority_boost: 100,
        is_pending: false,
    });
    out.push(Candidate {
        text: now_ms.to_string(),
        comment: Some(format!("{prefix}Unix 时间戳 (毫秒)")),
        source_plugin: PLUGIN_ID.to_string(),
        priority_boost: 90,
        is_pending: false,
    });
    out.push(Candidate {
        text: cst.format_ymdhms(),
        comment: Some("当前时间 (CST +08:00)".to_string()),
        source_plugin: PLUGIN_ID.to_string(),
        priority_boost: 85,
        is_pending: false,
    });
    out.push(Candidate {
        text: utc.format_iso_utc(false),
        comment: Some("当前时间 (UTC ISO-8601)".to_string()),
        source_plugin: PLUGIN_ID.to_string(),
        priority_boost: 80,
        is_pending: false,
    });
    out.extend(clip_decoded.iter().cloned());
}

fn append_uuid_candidates(
    out: &mut Vec<Candidate>,
    now_ms: u64,
    entropy: &[u8],
    hint_prefix: Option<&str>,
) {
    let v7 = format_uuid_v7(now_ms, entropy);
    let v4 = format_uuid_v4(entropy.get(16..).unwrap_or(entropy));
    let v4_compact = v4.replace('-', "");
    let prefix = hint_prefix.unwrap_or("");
    out.push(Candidate {
        text: v7,
        comment: Some(format!("{prefix}UUID v7 (时间有序)")),
        source_plugin: PLUGIN_ID.to_string(),
        priority_boost: 100,
        is_pending: false,
    });
    out.push(Candidate {
        text: v4,
        comment: Some("UUID v4 (随机)".to_string()),
        source_plugin: PLUGIN_ID.to_string(),
        priority_boost: 95,
        is_pending: false,
    });
    out.push(Candidate {
        text: v4_compact,
        comment: Some("UUID v4 (32位紧凑十六进制)".to_string()),
        source_plugin: PLUGIN_ID.to_string(),
        priority_boost: 85,
        is_pending: false,
    });
}

fn append_pwd_candidates(
    out: &mut Vec<Candidate>,
    len_arg: Option<&str>,
    entropy: &[u8],
    hint_prefix: Option<&str>,
) {
    let len = len_arg
        .and_then(|s| s.trim().parse::<usize>().ok())
        .unwrap_or(DEFAULT_PWD_LEN)
        .clamp(MIN_PWD_LEN, MAX_PWD_LEN);
    let strong = generate_password(len, true, entropy);
    let alnum = generate_password(len, false, entropy.get(128..).unwrap_or(entropy));
    let prefix = hint_prefix.unwrap_or("");
    out.push(Candidate {
        text: strong,
        comment: Some(format!("{prefix}高强度随机密码 ({len}位含符号)")),
        source_plugin: PLUGIN_ID.to_string(),
        priority_boost: 100,
        is_pending: false,
    });
    out.push(Candidate {
        text: alnum,
        comment: Some(format!("字母数字密码 ({len}位)")),
        source_plugin: PLUGIN_ID.to_string(),
        priority_boost: 90,
        is_pending: false,
    });
}

fn append_rq_candidates(out: &mut Vec<Candidate>, now_ms: u64, hint_prefix: Option<&str>) {
    let cst = CivilDateTime::from_unix_ms(now_ms as i64, CST_OFFSET_SECS);
    let ymd = cst.format_ymd();
    let zh_date = format!("{}年{}月{}日", cst.year, cst.month, cst.day);
    let compact = format!("{:04}{:02}{:02}", cst.year, cst.month, cst.day);
    let weekday = cst.weekday_zh();
    let prefix = hint_prefix.unwrap_or("");

    if let Some(lunar_dt) = solar_to_lunar(cst.year, cst.month, cst.day) {
        out.push(Candidate {
            text: ymd,
            comment: Some(format!("{prefix}{weekday} | {}", lunar_dt.full_label())),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: 100,
            is_pending: false,
        });
        out.push(Candidate {
            text: zh_date,
            comment: Some(format!("{weekday} | {}", lunar_dt.short_label())),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: 95,
            is_pending: false,
        });
        out.push(Candidate {
            text: lunar_dt.full_label(),
            comment: Some(format!("{}年 · {}年", lunar_dt.ganzhi, lunar_dt.zodiac)),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: 90,
            is_pending: false,
        });
    } else {
        out.push(Candidate {
            text: ymd,
            comment: Some(format!("{prefix}{weekday}")),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: 100,
            is_pending: false,
        });
        out.push(Candidate {
            text: zh_date,
            comment: Some(weekday.to_string()),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: 95,
            is_pending: false,
        });
    }
    out.push(Candidate {
        text: compact,
        comment: Some("紧凑日期 (YYYYMMDD)".to_string()),
        source_plugin: PLUGIN_ID.to_string(),
        priority_boost: 80,
        is_pending: false,
    });
}

/// Pure entry point for generating `dev-toolkit` candidates (testable deterministically).
pub fn generate_candidates(
    raw_input: &str,
    clipboard_preview: Option<&str>,
    now_ms: u64,
    entropy: &[u8],
) -> Vec<Candidate> {
    let trimmed = raw_input.trim();
    let mut out = Vec::new();

    let clip_decoded = clipboard_preview
        .and_then(extract_unix_timestamp)
        .map(|ts| build_decoded_timestamp_candidates(ts, 96))
        .unwrap_or_default();

    if trimmed == "/" || trimmed == "/?" || trimmed == "/help" || trimmed == "/h" {
        out.extend(clip_decoded);
        let now_secs = now_ms / 1000;
        let cst = CivilDateTime::from_unix_ms(now_ms as i64, CST_OFFSET_SECS);
        out.push(Candidate {
            text: now_secs.to_string(),
            comment: Some("指令 /ts [时间戳] · 插入当前秒级时间戳或解析剪贴板".to_string()),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: 95,
            is_pending: false,
        });
        out.push(Candidate {
            text: format_uuid_v7(now_ms, entropy),
            comment: Some("指令 /uuid · 生成 UUID v7 / v4 随机标识符".to_string()),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: 92,
            is_pending: false,
        });
        out.push(Candidate {
            text: generate_password(DEFAULT_PWD_LEN, true, entropy),
            comment: Some("指令 /pwd [长度] · 生成随机密码 (默认16位)".to_string()),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: 90,
            is_pending: false,
        });
        out.push(Candidate {
            text: cst.format_ymd(),
            comment: Some("指令 /rq 或 rq · 插入公历/农历日期 (/e 表情 · =算式)".to_string()),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: 88,
            is_pending: false,
        });
        return out;
    }

    if trimmed == "/ts" || trimmed.starts_with("/ts ") {
        let arg = trimmed.strip_prefix("/ts").unwrap_or("").trim();
        append_ts_candidates(&mut out, arg, &clip_decoded, now_ms, None);
        return out;
    }

    if trimmed == "/t" {
        append_ts_candidates(
            &mut out,
            "",
            &clip_decoded,
            now_ms,
            Some("补全 /ts [时间戳] · "),
        );
        return out;
    }

    if trimmed == "/uuid" || trimmed.starts_with("/uuid ") {
        append_uuid_candidates(&mut out, now_ms, entropy, None);
        return out;
    }

    if matches!(trimmed, "/u" | "/uu" | "/uui") {
        append_uuid_candidates(&mut out, now_ms, entropy, Some("补全 /uuid · "));
        return out;
    }

    if trimmed == "/pwd" || trimmed.starts_with("/pwd ") {
        let arg = trimmed.strip_prefix("/pwd").map(str::trim);
        append_pwd_candidates(&mut out, arg, entropy, None);
        return out;
    }

    if matches!(trimmed, "/p" | "/pw") {
        append_pwd_candidates(&mut out, None, entropy, Some("补全 /pwd [长度] · "));
        return out;
    }

    if trimmed == "rq"
        || trimmed == "/rq"
        || trimmed.starts_with("rq ")
        || trimmed.starts_with("/rq ")
    {
        append_rq_candidates(&mut out, now_ms, None);
        return out;
    }

    if trimmed == "/r" {
        append_rq_candidates(&mut out, now_ms, Some("补全 /rq · "));
        return out;
    }

    // Do not hijack unrelated slash commands owned by other plugins (`/e`, `/tr`, `/fix`, ...).
    if trimmed.starts_with('/') {
        return out;
    }

    // Automatic clipboard timestamp decode outside slash commands.
    if !clip_decoded.is_empty() {
        out.extend(clip_decoded);
    }

    out
}

/// Detected 10-digit (seconds) or 13-digit (milliseconds) Unix timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectedTimestamp {
    Seconds(i64),
    Millis(i64),
}

/// Extracts a standalone 10-digit or 13-digit Unix timestamp from text (e.g. clipboard preview).
pub fn extract_unix_timestamp(text: &str) -> Option<DetectedTimestamp> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let len = i - start;
            let left_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
            let right_ok = i == bytes.len() || !bytes[i].is_ascii_alphanumeric();
            if left_ok && right_ok {
                let token = &text[start..i];
                if len == 10 {
                    if let Ok(sec) = token.parse::<i64>() {
                        if (1_000_000_000..=9_999_999_999).contains(&sec) {
                            return Some(DetectedTimestamp::Seconds(sec));
                        }
                    }
                } else if len == 13 {
                    if let Ok(ms) = token.parse::<i64>() {
                        if (1_000_000_000_000..=9_999_999_999_999).contains(&ms) {
                            return Some(DetectedTimestamp::Millis(ms));
                        }
                    }
                }
            }
        } else {
            i += 1;
        }
    }
    None
}

fn build_decoded_timestamp_candidates(ts: DetectedTimestamp, base_boost: i32) -> Vec<Candidate> {
    let (unix_ms, unit_label, raw_val, has_ms) = match ts {
        DetectedTimestamp::Seconds(s) => (s.saturating_mul(1000), "秒", s, false),
        DetectedTimestamp::Millis(ms) => (ms, "毫秒", ms, true),
    };
    let cst = CivilDateTime::from_unix_ms(unix_ms, CST_OFFSET_SECS);
    let utc = CivilDateTime::from_unix_ms(unix_ms, 0);

    let cst_str = if has_ms {
        format!("{}.{:03}", cst.format_ymdhms(), cst.millis)
    } else {
        cst.format_ymdhms()
    };

    vec![
        Candidate {
            text: cst_str,
            comment: Some(format!(
                "剪贴板时间戳反解 (CST +08:00 · {unit_label}: {raw_val})"
            )),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: base_boost,
            is_pending: false,
        },
        Candidate {
            text: utc.format_iso_utc(has_ms),
            comment: Some(format!("剪贴板时间戳反解 (UTC · {unit_label}: {raw_val})")),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: base_boost - 1,
            is_pending: false,
        },
    ]
}

fn format_uuid_v7(now_ms: u64, entropy: &[u8]) -> String {
    let mut b = [0u8; 16];
    let ts_bytes = now_ms.to_be_bytes();
    b[0..6].copy_from_slice(&ts_bytes[2..8]);
    for (i, slot) in b.iter_mut().enumerate().skip(6) {
        *slot = entropy
            .get(i - 6)
            .copied()
            .unwrap_or((i as u8).wrapping_mul(37));
    }
    b[6] = (b[6] & 0x0f) | 0x70;
    b[8] = (b[8] & 0x3f) | 0x80;
    format_uuid_bytes(&b)
}

fn format_uuid_v4(entropy: &[u8]) -> String {
    let mut b = [0u8; 16];
    for (i, slot) in b.iter_mut().enumerate() {
        *slot = entropy
            .get(i)
            .copied()
            .unwrap_or((i as u8).wrapping_mul(53).wrapping_add(11));
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format_uuid_bytes(&b)
}

fn format_uuid_bytes(b: &[u8; 16]) -> String {
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

fn generate_password(len: usize, include_symbols: bool, entropy: &[u8]) -> String {
    let mut cursor = 0usize;
    let mut next_byte = || -> u8 {
        if entropy.is_empty() {
            cursor += 1;
            return (cursor as u8).wrapping_mul(73);
        }
        let idx = cursor % entropy.len();
        let mix = (cursor / entropy.len()) as u8;
        cursor += 1;
        entropy[idx].wrapping_add(mix.wrapping_mul(31))
    };

    let mut pick = |alphabet: &[u8]| -> u8 {
        let n = alphabet.len();
        let limit = 256 - (256 % n);
        for _ in 0..8 {
            let b = next_byte() as usize;
            if b < limit {
                return alphabet[b % n];
            }
        }
        alphabet[(next_byte() as usize) % n]
    };

    let mut chars = Vec::with_capacity(len);
    chars.push(pick(UPPER_CHARS));
    chars.push(pick(LOWER_CHARS));
    chars.push(pick(DIGIT_CHARS));
    if include_symbols {
        chars.push(pick(SYMBOL_CHARS));
    }

    let pool = if include_symbols {
        ALL_STRONG_CHARS
    } else {
        ALL_ALNUM_CHARS
    };
    while chars.len() < len {
        chars.push(pick(pool));
    }

    // Fisher-Yates shuffle
    for i in (1..chars.len()).rev() {
        let j = (next_byte() as usize) % (i + 1);
        chars.swap(i, j);
    }

    String::from_utf8_lossy(&chars).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_10_and_13_digit_clipboard_timestamps() {
        assert_eq!(
            extract_unix_timestamp("1764058080"),
            Some(DetectedTimestamp::Seconds(1_764_058_080))
        );
        assert_eq!(
            extract_unix_timestamp("  ts = 1764058080123  "),
            Some(DetectedTimestamp::Millis(1_764_058_080_123))
        );
        // 11-digit phone number must not be treated as a timestamp
        assert_eq!(extract_unix_timestamp("13800138000"), None);

        let cands = generate_candidates("", Some("1764058080"), 1_764_058_080_000, &[42; 256]);
        assert!(cands.iter().any(|c| c.text == "2025-11-25 16:08:00"));
        assert!(cands.iter().any(|c| c.text == "2025-11-25T08:08:00Z"));
    }

    #[test]
    fn ts_uuid_pwd_and_rq_commands_work() {
        let mut entropy = [0u8; 256];
        for (i, b) in entropy.iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(17).wrapping_add(3);
        }
        let now_ms = 1_764_058_080_456u64;

        let ts_cands = generate_candidates("/ts", None, now_ms, &entropy);
        assert_eq!(ts_cands[0].text, "1764058080");
        assert_eq!(ts_cands[1].text, "1764058080456");

        let uuid_cands = generate_candidates("/uuid", None, now_ms, &entropy);
        assert_eq!(uuid_cands[0].text.len(), 36);
        assert_eq!(&uuid_cands[0].text[14..15], "7");
        assert_eq!(uuid_cands[1].text.len(), 36);
        assert_eq!(&uuid_cands[1].text[14..15], "4");

        let pwd_cands = generate_candidates("/pwd 20", None, now_ms, &entropy);
        assert_eq!(pwd_cands[0].text.len(), 20);
        assert!(pwd_cands[0].text.bytes().any(|b| b.is_ascii_uppercase()));
        assert!(pwd_cands[0].text.bytes().any(|b| b.is_ascii_lowercase()));
        assert!(pwd_cands[0].text.bytes().any(|b| b.is_ascii_digit()));
        assert!(pwd_cands[0].text.bytes().any(|b| SYMBOL_CHARS.contains(&b)));

        let rq_cands = generate_candidates("rq", None, now_ms, &entropy);
        assert_eq!(rq_cands[0].text, "2025-11-25");
        assert!(rq_cands.iter().any(|c| c.text == "农历乙巳年十月初六"));

        let slash_hints = generate_candidates("/", None, now_ms, &entropy);
        assert!(slash_hints.len() >= 4);
        assert!(slash_hints
            .iter()
            .any(|c| c.comment.as_deref().is_some_and(|m| m.contains("/ts"))));
        let partial_t = generate_candidates("/t", None, now_ms, &entropy);
        assert_eq!(partial_t[0].text, "1764058080");
        assert!(generate_candidates("/e", Some("1764058080"), now_ms, &entropy).is_empty());
    }

    #[test]
    fn lunar_calendar_matches_known_spring_festivals() {
        let l2024 = solar_to_lunar(2024, 2, 10).unwrap();
        assert_eq!(l2024.ganzhi, "甲辰");
        assert_eq!(l2024.short_label(), "正月大".replace("大", "初一"));
        assert_eq!(l2024.day_name, "初一");

        let l2025 = solar_to_lunar(2025, 1, 29).unwrap();
        assert_eq!(l2025.ganzhi, "乙巳");
        assert_eq!(l2025.short_label(), "正月初一");

        let l2026 = solar_to_lunar(2026, 2, 17).unwrap();
        assert_eq!(l2026.ganzhi, "丙午");
        assert_eq!(l2026.short_label(), "正月初一");
    }
}
