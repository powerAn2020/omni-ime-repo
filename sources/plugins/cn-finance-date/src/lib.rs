//! Command Palette RMB uppercase, date formatting, and Unix timestamp Wasm plugin (`omniime:plugin@1.2.0`).

#![allow(clippy::too_many_arguments)]

wit_bindgen::generate!({
    path: "../../proto/wit/omniime-plugin.wit",
    world: "omniime-plugin",
});

use std::time::{SystemTime, UNIX_EPOCH};

const PLUGIN_ID: &str = "org.omniime.cn-finance-date";
const CST_OFFSET_SECS: i64 = 8 * 3600;

const CN_DIGITS: [&str; 10] = ["零", "壹", "贰", "叁", "肆", "伍", "陆", "柒", "捌", "玖"];
const CN_SMALL_UNITS: [&str; 4] = ["", "拾", "佰", "仟"];
const CN_SECTION_UNITS: [&str; 5] = ["", "万", "亿", "兆", "京"];
const WEEKDAYS_ZH: [&str; 7] = [
    "星期日",
    "星期一",
    "星期二",
    "星期三",
    "星期四",
    "星期五",
    "星期六",
];

struct CnFinanceDate;

impl Guest for CnFinanceDate {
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
        evaluate_input(&ctx.raw_input, now_ms)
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
            message: Some("cn-finance-date does not provide clipboard actions".to_string()),
        }
    }
}

export!(CnFinanceDate);

/// Evaluates `/rmb`, `/date`, and `/ts` commands against the provided `now_ms`.
pub fn evaluate_input(raw_input: &str, now_ms: u64) -> Vec<Candidate> {
    let trimmed = raw_input.trim();
    if let Some(arg) = strip_command_prefix(trimmed, "/rmb") {
        return handle_rmb(arg.trim());
    }
    if let Some(arg) = strip_command_prefix(trimmed, "/date") {
        return handle_date(arg.trim(), now_ms);
    }
    if let Some(arg) = strip_command_prefix(trimmed, "/ts") {
        return handle_ts(arg.trim(), now_ms);
    }
    Vec::new()
}

fn strip_command_prefix<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = input.strip_prefix(prefix)?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest)
    } else {
        None
    }
}

fn cand(text: impl Into<String>, comment: impl Into<String>, priority_boost: i32) -> Candidate {
    Candidate {
        text: text.into(),
        comment: Some(comment.into()),
        source_plugin: PLUGIN_ID.to_string(),
        priority_boost,
        is_pending: false,
    }
}

fn handle_rmb(arg: &str) -> Vec<Candidate> {
    if arg.is_empty() || arg == "?" || arg.eq_ignore_ascii_case("help") {
        return vec![cand(
            "/rmb 1234.56",
            "人民币大写金额: 支持整数/两位小数及逗号分隔，最高支持兆/京位",
            60,
        )];
    }

    let Some(rmb) = amount_to_rmb_uppercase(arg) else {
        return Vec::new();
    };

    let mut out = vec![cand(rmb.clone(), format!("人民币大写 ({arg})"), 100)];
    if !rmb.starts_with("负") {
        out.push(cand(
            format!("人民币{rmb}"),
            "带货币前缀形式".to_string(),
            90,
        ));
    }
    out
}

/// Converts a decimal currency string (up to 兆/京, 2 decimal places) to Chinese financial uppercase RMB.
pub fn amount_to_rmb_uppercase(raw: &str) -> Option<String> {
    let mut s = raw.trim().replace([',', '_', ' '], "");
    if s.is_empty() {
        return None;
    }
    if let Some(rest) = s.strip_prefix('¥').or_else(|| s.strip_prefix('￥')) {
        s = rest.to_string();
    }

    let negative = if let Some(rest) = s.strip_prefix('-') {
        s = rest.to_string();
        true
    } else if let Some(rest) = s.strip_prefix('+') {
        s = rest.to_string();
        false
    } else {
        false
    };

    if s.is_empty() {
        return None;
    }

    let (int_raw, frac_raw) = match s.split_once('.') {
        Some((i, f)) => {
            if f.contains('.') {
                return None;
            }
            (i, f)
        }
        None => (s.as_str(), ""),
    };

    if (int_raw.is_empty() && frac_raw.is_empty())
        || !int_raw.bytes().all(|b| b.is_ascii_digit())
        || !frac_raw.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }

    let int_trimmed = int_raw.trim_start_matches('0');
    let mut int_val: u128 = if int_trimmed.is_empty() {
        0
    } else {
        if int_trimmed.len() > 20 {
            return None;
        }
        int_trimmed.parse().ok()?
    };

    // Parse up to 2 fractional digits (jiao, fen), rounding at the 3rd digit if provided.
    let mut frac_bytes = frac_raw.as_bytes().iter().map(|b| b - b'0');
    let mut jiao = frac_bytes.next().unwrap_or(0);
    let mut fen = frac_bytes.next().unwrap_or(0);
    let third = frac_bytes.next().unwrap_or(0);
    if third >= 5 {
        fen += 1;
        if fen >= 10 {
            fen = 0;
            jiao += 1;
            if jiao >= 10 {
                jiao = 0;
                int_val = int_val.checked_add(1)?;
            }
        }
    }

    if int_val == 0 && jiao == 0 && fen == 0 {
        return Some("零元整".to_string());
    }

    let mut out = String::new();
    if negative {
        out.push('负');
    }

    if int_val > 0 {
        out.push_str(&integer_to_cn_upper(int_val)?);
        out.push('元');
    }

    if jiao == 0 && fen == 0 {
        out.push('整');
    } else {
        if jiao > 0 {
            out.push_str(CN_DIGITS[jiao as usize]);
            out.push('角');
            if fen == 0 {
                out.push('整');
            }
        } else if int_val > 0 {
            out.push('零');
        }

        if fen > 0 {
            out.push_str(CN_DIGITS[fen as usize]);
            out.push('分');
        }
    }

    Some(out)
}

fn integer_to_cn_upper(mut n: u128) -> Option<String> {
    if n == 0 {
        return Some("零".to_string());
    }

    let mut sections: Vec<u16> = Vec::new();
    while n > 0 {
        sections.push((n % 10_000) as u16);
        n /= 10_000;
    }
    if sections.len() > CN_SECTION_UNITS.len() {
        return None;
    }

    let mut out = String::new();
    let mut need_zero = false;
    let top_idx = sections.len() - 1;

    for idx in (0..=top_idx).rev() {
        let sec = sections[idx];
        if sec == 0 {
            need_zero = true;
            continue;
        }

        // Emit a single "零" when crossing an all-zero section or when a lower section has leading zeros.
        if (need_zero || (idx < top_idx && sec < 1000)) && !out.is_empty() {
            out.push('零');
        }
        need_zero = false;

        out.push_str(&format_four_digits(sec));
        out.push_str(CN_SECTION_UNITS[idx]);
    }

    Some(out)
}

fn format_four_digits(sec: u16) -> String {
    let digits = [
        (sec / 1000) as usize,
        ((sec / 100) % 10) as usize,
        ((sec / 10) % 10) as usize,
        (sec % 10) as usize,
    ];
    let mut out = String::new();
    let mut seen_nonzero = false;
    let mut zero_pending = false;

    for (pos, &d) in digits.iter().enumerate() {
        let unit_idx = 3 - pos;
        if d == 0 {
            if seen_nonzero {
                zero_pending = true;
            }
        } else {
            if zero_pending {
                out.push('零');
                zero_pending = false;
            }
            seen_nonzero = true;
            out.push_str(CN_DIGITS[d]);
            out.push_str(CN_SMALL_UNITS[unit_idx]);
        }
    }
    out
}

fn handle_date(arg: &str, now_ms: u64) -> Vec<Candidate> {
    if arg == "?" || arg.eq_ignore_ascii_case("help") {
        return vec![cand(
            "/date 2026-12-06",
            "日期格式化: /date (今日) 或 /date YYYY-MM-DD",
            60,
        )];
    }

    if arg.is_empty() {
        let cst = CivilDateTime::from_unix_ms(now_ms as i64, CST_OFFSET_SECS);
        let utc = CivilDateTime::from_unix_ms(now_ms as i64, 0);
        return vec![
            cand(
                format!("{}年{}月{}日 {}", cst.year, cst.month, cst.day, cst.weekday_zh()),
                "今日中文日期 (+08:00)".to_string(),
                100,
            ),
            cand(cst.format_ymd(), "ISO 8601 日期".to_string(), 90),
            cand(
                format!("{:04}{:02}{:02}", cst.year, cst.month, cst.day),
                "紧凑日期 YYYYMMDD".to_string(),
                80,
            ),
            cand(cst.format_iso_offset(CST_OFFSET_SECS), "ISO 8601 (UTC+8)".to_string(), 70),
            cand(utc.format_iso_utc(false), "ISO 8601 (UTC)".to_string(), 60),
        ];
    }

    let Some((year, month, day)) = parse_date_ymd(arg) else {
        return Vec::new();
    };
    let days = days_from_civil(year, month, day);
    let weekday = WEEKDAYS_ZH[((days + 4).rem_euclid(7)) as usize];
    let iso = format!("{year:04}-{month:02}-{day:02}");
    let compact = format!("{year:04}{month:02}{day:02}");
    let epoch_cst_midnight = days * 86_400 - CST_OFFSET_SECS;

    vec![
        cand(
            format!("{year}年{month}月{day}日 {weekday}"),
            format!("中文日期 ({iso})"),
            100,
        ),
        cand(iso, "ISO 8601 日期".to_string(), 90),
        cand(compact, "紧凑日期 YYYYMMDD".to_string(), 80),
        cand(
            epoch_cst_midnight.to_string(),
            "当日 00:00:00 (+08:00) Unix 秒".to_string(),
            70,
        ),
    ]
}

fn handle_ts(arg: &str, now_ms: u64) -> Vec<Candidate> {
    if arg == "?" || arg.eq_ignore_ascii_case("help") {
        return vec![cand(
            "/ts 1700000000",
            "时间戳互转: /ts (当前) | /ts 1700000000 | /ts 2026-12-06 12:00:00",
            60,
        )];
    }

    if arg.is_empty() {
        let now_secs = now_ms / 1000;
        let cst = CivilDateTime::from_unix_ms(now_ms as i64, CST_OFFSET_SECS);
        let utc = CivilDateTime::from_unix_ms(now_ms as i64, 0);
        return vec![
            cand(
                now_secs.to_string(),
                format!("Unix 秒 | {} +08:00", cst.format_ymdhms()),
                100,
            ),
            cand(now_ms.to_string(), "Unix 毫秒 (ms)".to_string(), 90),
            cand(
                format!("{} +08:00", cst.format_ymdhms()),
                "UTC+8 格式化时间".to_string(),
                80,
            ),
            cand(utc.format_iso_utc(false), "UTC ISO 8601".to_string(), 70),
        ];
    }

    if let Some((unix_ms, is_ms_input)) = parse_unix_epoch_ms(arg) {
        let cst = CivilDateTime::from_unix_ms(unix_ms, CST_OFFSET_SECS);
        let utc = CivilDateTime::from_unix_ms(unix_ms, 0);
        let secs = unix_ms.div_euclid(1000);
        let counterpart = if is_ms_input {
            cand(secs.to_string(), "对应 Unix 秒".to_string(), 70)
        } else {
            cand(unix_ms.to_string(), "对应 Unix 毫秒".to_string(), 70)
        };
        return vec![
            cand(
                cst.format_ymdhms(),
                format!("UTC+8 ({} {})", cst.weekday_zh(), cst.format_iso_offset(CST_OFFSET_SECS)),
                100,
            ),
            cand(
                utc.format_iso_utc(is_ms_input),
                "UTC ISO 8601".to_string(),
                90,
            ),
            cand(
                format!(
                    "{}年{}月{}日 {:02}:{:02}:{:02} (+08:00)",
                    cst.year, cst.month, cst.day, cst.hour, cst.minute, cst.second
                ),
                format!("UTC+8 中文时间 ({})", cst.weekday_zh()),
                80,
            ),
            counterpart,
        ];
    }

    if let Some((unix_secs, assumed_tz)) = parse_datetime_to_unix_secs(arg) {
        let unix_ms = unix_secs * 1000;
        let cst = CivilDateTime::from_unix_ms(unix_ms, CST_OFFSET_SECS);
        let utc = CivilDateTime::from_unix_ms(unix_ms, 0);
        return vec![
            cand(
                unix_secs.to_string(),
                format!("Unix 秒 ({assumed_tz} -> {} +08:00)", cst.format_ymdhms()),
                100,
            ),
            cand(unix_ms.to_string(), "Unix 毫秒 (ms)".to_string(), 90),
            cand(utc.format_iso_utc(false), "UTC ISO 8601".to_string(), 80),
        ];
    }

    Vec::new()
}

fn parse_unix_epoch_ms(input: &str) -> Option<(i64, bool)> {
    let s = input.trim();
    if let Some(raw) = s.strip_suffix("ms").or_else(|| s.strip_suffix("MS")) {
        let ms: i64 = raw.trim().parse().ok()?;
        return Some((ms, true));
    }
    if let Some(raw) = s.strip_suffix('s').or_else(|| s.strip_suffix('S')) {
        let secs: i64 = raw.trim().parse().ok()?;
        return Some((secs.checked_mul(1000)?, false));
    }

    let val: i64 = s.parse().ok()?;
    // 12+ digits (or >= 100_000_000_000) are treated as milliseconds; up to 11 digits as seconds.
    if val.abs() >= 100_000_000_000 {
        Some((val, true))
    } else {
        Some((val.checked_mul(1000)?, false))
    }
}

fn parse_date_ymd(input: &str) -> Option<(i64, u32, u32)> {
    let s = input.trim();
    if s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()) {
        let y: i64 = s[0..4].parse().ok()?;
        let m: u32 = s[4..6].parse().ok()?;
        let d: u32 = s[6..8].parse().ok()?;
        return validate_ymd(y, m, d);
    }
    let sep = if s.contains('-') {
        '-'
    } else if s.contains('/') {
        '/'
    } else {
        return None;
    };
    let parts: Vec<&str> = s.split(sep).collect();
    if parts.len() != 3 {
        return None;
    }
    let y: i64 = parts[0].parse().ok()?;
    let m: u32 = parts[1].parse().ok()?;
    let d: u32 = parts[2].parse().ok()?;
    validate_ymd(y, m, d)
}

fn parse_datetime_to_unix_secs(input: &str) -> Option<(i64, &'static str)> {
    let mut s = input.trim();
    let mut offset_secs = CST_OFFSET_SECS;
    let mut tz_label = "+08:00";

    if let Some(rest) = s.strip_suffix('Z').or_else(|| s.strip_suffix('z')) {
        s = rest.trim();
        offset_secs = 0;
        tz_label = "UTC";
    } else if let Some(rest) = s.strip_suffix("+08:00") {
        s = rest.trim();
    } else if let Some(rest) = s.strip_suffix("+00:00") {
        s = rest.trim();
        offset_secs = 0;
        tz_label = "UTC";
    }

    if let Some((date_part, time_part)) = s.split_once([' ', 'T', 't']) {
        let (y, m, d) = parse_date_ymd(date_part)?;
        let (hh, mm, ss) = parse_hms(time_part.trim())?;
        let days = days_from_civil(y, m, d);
        let secs = days * 86_400 + (hh as i64) * 3600 + (mm as i64) * 60 + (ss as i64) - offset_secs;
        Some((secs, tz_label))
    } else {
        let (y, m, d) = parse_date_ymd(s)?;
        let days = days_from_civil(y, m, d);
        let secs = days * 86_400 - offset_secs;
        Some((secs, tz_label))
    }
}

fn parse_hms(input: &str) -> Option<(u32, u32, u32)> {
    let parts: Vec<&str> = input.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    let hh: u32 = parts[0].parse().ok()?;
    let mm: u32 = parts[1].parse().ok()?;
    let ss: u32 = if parts.len() == 3 {
        let sec_str = parts[2].split('.').next().unwrap_or("");
        sec_str.parse().ok()?
    } else {
        0
    };
    if hh < 24 && mm < 60 && ss < 60 {
        Some((hh, mm, ss))
    } else {
        None
    }
}

fn validate_ymd(y: i64, m: u32, d: u32) -> Option<(i64, u32, u32)> {
    if !(1..=9999).contains(&y) || !(1..=12).contains(&m) || d == 0 {
        return None;
    }
    if d <= days_in_month(y, m) {
        Some((y, m, d))
    } else {
        None
    }
}

fn is_leap_year(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0)
}

fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CivilDateTime {
    year: i64,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    millis: u32,
    weekday_sun0: usize,
}

impl CivilDateTime {
    fn from_unix_ms(unix_ms: i64, offset_secs: i64) -> Self {
        let total_secs = unix_ms.div_euclid(1000) + offset_secs;
        let millis = unix_ms.rem_euclid(1000) as u32;
        let days = total_secs.div_euclid(86_400);
        let secs_of_day = total_secs.rem_euclid(86_400) as u32;
        let (year, month, day) = civil_from_days(days);
        let weekday_sun0 = (days + 4).rem_euclid(7) as usize;
        Self {
            year,
            month,
            day,
            hour: secs_of_day / 3600,
            minute: (secs_of_day % 3600) / 60,
            second: secs_of_day % 60,
            millis,
            weekday_sun0,
        }
    }

    fn weekday_zh(&self) -> &'static str {
        WEEKDAYS_ZH[self.weekday_sun0 % 7]
    }

    fn format_ymd(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    fn format_ymdhms(&self) -> String {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }

    fn format_iso_utc(&self, with_millis: bool) -> String {
        if with_millis {
            format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
                self.year, self.month, self.day, self.hour, self.minute, self.second, self.millis
            )
        } else {
            format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
                self.year, self.month, self.day, self.hour, self.minute, self.second
            )
        }
    }

    fn format_iso_offset(&self, offset_secs: i64) -> String {
        let sign = if offset_secs >= 0 { '+' } else { '-' };
        let abs = offset_secs.abs();
        let oh = abs / 3600;
        let om = (abs % 3600) / 60;
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{sign}{oh:02}:{om:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = m as u64;
    let d = d as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_rmb_uppercase_with_zero_and_large_units() {
        assert_eq!(
            amount_to_rmb_uppercase("1234.56").as_deref(),
            Some("壹仟贰佰叁拾肆元伍角陆分")
        );
        assert_eq!(
            amount_to_rmb_uppercase("0").as_deref(),
            Some("零元整")
        );
        assert_eq!(
            amount_to_rmb_uppercase("1000.00").as_deref(),
            Some("壹仟元整")
        );
        assert_eq!(
            amount_to_rmb_uppercase("1001").as_deref(),
            Some("壹仟零壹元整")
        );
        assert_eq!(
            amount_to_rmb_uppercase("10001").as_deref(),
            Some("壹万零壹元整")
        );
        assert_eq!(
            amount_to_rmb_uppercase("100000000").as_deref(),
            Some("壹亿元整")
        );
        assert_eq!(
            amount_to_rmb_uppercase("100000001").as_deref(),
            Some("壹亿零壹元整")
        );
        assert_eq!(
            amount_to_rmb_uppercase("100100000").as_deref(),
            Some("壹亿零壹拾万元整")
        );
        assert_eq!(
            amount_to_rmb_uppercase("1000000000000").as_deref(),
            Some("壹兆元整")
        );
        assert_eq!(
            amount_to_rmb_uppercase("10.05").as_deref(),
            Some("壹拾元零伍分")
        );
        assert_eq!(
            amount_to_rmb_uppercase("10.5").as_deref(),
            Some("壹拾元伍角整")
        );
        assert_eq!(
            amount_to_rmb_uppercase("0.05").as_deref(),
            Some("伍分")
        );
        assert_eq!(
            amount_to_rmb_uppercase("-1,234.50").as_deref(),
            Some("负壹仟贰佰叁拾肆元伍角整")
        );
    }

    #[test]
    fn formats_today_and_explicit_dates() {
        // 2026-12-06T09:30:00Z -> 2026-12-06 17:30:00 +08:00 (Sunday)
        let now_ms = 1_796_549_400_000u64;
        let today = evaluate_input("/date", now_ms);
        assert_eq!(today[0].text, "2026年12月6日 星期日");
        assert_eq!(today[1].text, "2026-12-06");
        assert_eq!(today[2].text, "20261206");
        assert_eq!(today[3].text, "2026-12-06T17:30:00+08:00");
        assert_eq!(today[4].text, "2026-12-06T09:30:00Z");

        let parsed = evaluate_input("/date 2024-02-29", 0);
        assert_eq!(parsed[0].text, "2024年2月29日 星期四");
        assert_eq!(parsed[1].text, "2024-02-29");
        assert_eq!(parsed[2].text, "20240229");

        // Invalid leap day
        assert!(evaluate_input("/date 2025-02-29", 0).is_empty());
    }

    #[test]
    fn converts_unix_timestamps_bidirectionally() {
        // 1700000000 = 2023-11-14T22:13:20Z = 2023-11-15 06:13:20 +08:00
        let decoded = evaluate_input("/ts 1700000000", 0);
        assert_eq!(decoded[0].text, "2023-11-15 06:13:20");
        assert_eq!(decoded[1].text, "2023-11-14T22:13:20Z");
        assert_eq!(decoded[3].text, "1700000000000");

        let decoded_ms = evaluate_input("/ts 1700000000123", 0);
        assert_eq!(decoded_ms[0].text, "2023-11-15 06:13:20");
        assert_eq!(decoded_ms[1].text, "2023-11-14T22:13:20.123Z");
        assert_eq!(decoded_ms[3].text, "1700000000");

        let encoded = evaluate_input("/ts 2023-11-15 06:13:20", 0);
        assert_eq!(encoded[0].text, "1700000000");
        assert_eq!(encoded[1].text, "1700000000000");
    }
}
