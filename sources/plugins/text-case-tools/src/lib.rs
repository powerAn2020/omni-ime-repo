//! Command Palette case converter & clipboard text/JSON formatter Wasm plugin (`omniime:plugin@1.2.0`).

#![allow(clippy::too_many_arguments)]

wit_bindgen::generate!({
    path: "../../proto/wit/omniime-plugin.wit",
    world: "omniime-plugin",
});

const PLUGIN_ID: &str = "org.omniime.text-case-tools";

struct TextCaseTools;

impl Guest for TextCaseTools {
    fn plugin_id() -> String {
        PLUGIN_ID.to_string()
    }

    fn provide_candidates(ctx: InputContext) -> Vec<Candidate> {
        if ctx.is_password_field {
            return Vec::new();
        }
        evaluate_input(&ctx.raw_input)
    }

    fn filter_candidates(_ctx: InputContext, items: Vec<Candidate>) -> Vec<Candidate> {
        items
    }

    fn transform_clipboard(_entry: ClipboardEntry) -> Option<ClipboardEntry> {
        None
    }

    fn clipboard_action(action_id: String, entry: ClipboardEntry) -> ClipboardActionResult {
        if !matches!(action_id.as_str(), "" | "format_text") {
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
                message: Some("剪贴板条目无文本内容".to_string()),
            };
        };

        format_clipboard_text(raw_text)
    }
}

export!(TextCaseTools);

/// Evaluates `/case ...` input into camel/Pascal/snake/kebab/SCREAMING_SNAKE candidates.
pub fn evaluate_input(raw_input: &str) -> Vec<Candidate> {
    let trimmed = raw_input.trim();
    let Some(rest) = strip_command_prefix(trimmed, "/case") else {
        return Vec::new();
    };
    let expr = rest.trim();
    if expr.is_empty() || expr == "?" || expr.eq_ignore_ascii_case("help") {
        return vec![Candidate {
            text: "/case ".to_string(),
            comment: Some(
                "代码命名转换: /case hello world 或 /case foo_barBaz -> camel/Pascal/snake/kebab/SCREAMING"
                    .to_string(),
            ),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: 60,
            is_pending: false,
        }];
    }

    let words = split_identifier_words(expr);
    if words.is_empty() {
        return Vec::new();
    }

    let variants = CaseVariants::from_words(&words);
    vec![
        make_cand(variants.camel, "camelCase", 100),
        make_cand(variants.pascal, "PascalCase", 95),
        make_cand(variants.snake, "snake_case", 90),
        make_cand(variants.kebab, "kebab-case", 85),
        make_cand(variants.screaming_snake, "SCREAMING_SNAKE_CASE", 80),
    ]
}

fn strip_command_prefix<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = input.strip_prefix(prefix)?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest)
    } else {
        None
    }
}

fn make_cand(text: String, comment: &str, priority_boost: i32) -> Candidate {
    Candidate {
        text,
        comment: Some(comment.to_string()),
        source_plugin: PLUGIN_ID.to_string(),
        priority_boost,
        is_pending: false,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseVariants {
    pub camel: String,
    pub pascal: String,
    pub snake: String,
    pub kebab: String,
    pub screaming_snake: String,
}

impl CaseVariants {
    pub fn from_words(words: &[String]) -> Self {
        let lower_words: Vec<String> = words.iter().map(|w| w.to_ascii_lowercase()).collect();

        let mut camel = String::new();
        let mut pascal = String::new();
        for (i, w) in lower_words.iter().enumerate() {
            let cap = capitalize_ascii(w);
            pascal.push_str(&cap);
            if i == 0 {
                camel.push_str(w);
            } else {
                camel.push_str(&cap);
            }
        }

        let snake = lower_words.join("_");
        let kebab = lower_words.join("-");
        let screaming_snake = lower_words
            .iter()
            .map(|w| w.to_ascii_uppercase())
            .collect::<Vec<_>>()
            .join("_");

        Self {
            camel,
            pascal,
            snake,
            kebab,
            screaming_snake,
        }
    }
}

fn capitalize_ascii(word: &str) -> String {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(word.len());
    out.push(first.to_ascii_uppercase());
    out.push_str(chars.as_str());
    out
}

/// Splits an arbitrary phrase or mixed-case identifier (`foo_barBaz`, `HTTPServer`, `hello-world`) into words.
pub fn split_identifier_words(input: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = input.chars().collect();

    for (idx, &ch) in chars.iter().enumerate() {
        if !ch.is_alphanumeric() {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            continue;
        }

        if !current.is_empty() && ch.is_ascii_uppercase() {
            let prev = chars[idx - 1];
            let next_is_lower = chars
                .get(idx + 1)
                .is_some_and(|c| c.is_ascii_lowercase());
            if prev.is_ascii_lowercase()
                || prev.is_ascii_digit()
                || (prev.is_ascii_uppercase() && next_is_lower)
            {
                words.push(std::mem::take(&mut current));
            }
        }

        current.push(ch);
    }

    if !current.is_empty() {
        words.push(current);
    }
    words
}

/// Formats clipboard text: pretty-prints valid JSON, converts single-line identifiers, or cleans whitespace/blank lines.
pub fn format_clipboard_text(raw: &str) -> ClipboardActionResult {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return ClipboardActionResult {
            success: false,
            updated_text: None,
            message: Some("剪贴板内容为空".to_string()),
        };
    }

    // 1. Pretty-print valid JSON object or array.
    if (trimmed.starts_with('{') || trimmed.starts_with('[')) && trimmed.len() <= 256 * 1024 {
        if let Some(pretty) = pretty_print_json(trimmed) {
            if pretty == raw {
                return ClipboardActionResult {
                    success: true,
                    updated_text: None,
                    message: Some("JSON 已是标准缩进格式".to_string()),
                };
            }
            return ClipboardActionResult {
                success: true,
                updated_text: Some(pretty),
                message: Some("已格式化 JSON (2 空格缩进)".to_string()),
            };
        }
    }

    // 2. Clean single-line identifier conversion if input is an identifier without spaces.
    if !trimmed.contains('\n') && !trimmed.contains('\r') {
        if let Some((converted, summary)) = try_convert_single_line_identifier(trimmed) {
            return ClipboardActionResult {
                success: true,
                updated_text: Some(converted),
                message: Some(summary),
            };
        }
    }

    // 3. General whitespace normalization: normalize CRLF, trim trailing spaces, collapse excess blank lines.
    let cleaned = clean_multiline_whitespace(raw);
    if cleaned == raw {
        ClipboardActionResult {
            success: true,
            updated_text: None,
            message: Some("文本已处于整洁格式".to_string()),
        }
    } else {
        ClipboardActionResult {
            success: true,
            updated_text: Some(cleaned),
            message: Some("已清理尾随空格与多余空行".to_string()),
        }
    }
}

fn try_convert_single_line_identifier(trimmed: &str) -> Option<(String, String)> {
    if trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return None;
    }
    let words = split_identifier_words(trimmed);
    if words.len() < 2 {
        return None;
    }

    let variants = CaseVariants::from_words(&words);
    let target = if trimmed == variants.camel || trimmed == variants.pascal {
        variants.snake.clone()
    } else {
        variants.camel.clone()
    };

    if target == trimmed {
        return None;
    }

    let summary = format!(
        "命名转换: {} | {} | {} | {}",
        variants.camel, variants.pascal, variants.snake, variants.kebab
    );
    Some((target, summary))
}

fn clean_multiline_whitespace(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<&str> = normalized.lines().map(|l| l.trim_end()).collect();

    while lines.first().is_some_and(|l| l.is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }

    let mut out_lines = Vec::with_capacity(lines.len());
    let mut prev_blank = false;
    for line in lines {
        if line.is_empty() {
            if !prev_blank {
                out_lines.push("");
                prev_blank = true;
            }
        } else {
            out_lines.push(line);
            prev_blank = false;
        }
    }

    let joined = out_lines.join("\n");
    if out_lines.len() == 1 {
        joined.trim_start().to_string()
    } else {
        joined
    }
}

#[derive(Debug, Clone, PartialEq)]
enum JsonVal {
    Null,
    Bool(bool),
    Number(String),
    Str(String),
    Array(Vec<JsonVal>),
    Object(Vec<(String, JsonVal)>),
}

/// Pure-Rust RFC 8259 JSON parser and 2-space pretty-printer.
pub fn pretty_print_json(input: &str) -> Option<String> {
    let mut parser = JsonParser {
        bytes: input.as_bytes(),
        pos: 0,
    };
    parser.skip_ws();
    let val = parser.parse_value(0)?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return None;
    }
    let mut out = String::with_capacity(input.len() + 32);
    write_json_pretty(&val, 0, &mut out);
    Some(out)
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\n' | b'\r') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self, depth: usize) -> Option<JsonVal> {
        if depth > 64 {
            return None;
        }
        self.skip_ws();
        match self.peek()? {
            b'{' => self.parse_object(depth + 1),
            b'[' => self.parse_array(depth + 1),
            b'"' => self.parse_string().map(JsonVal::Str),
            b't' => self.expect_bytes(b"true").map(|()| JsonVal::Bool(true)),
            b'f' => self.expect_bytes(b"false").map(|()| JsonVal::Bool(false)),
            b'n' => self.expect_bytes(b"null").map(|()| JsonVal::Null),
            b'-' | b'0'..=b'9' => self.parse_number().map(JsonVal::Number),
            _ => None,
        }
    }

    fn expect_bytes(&mut self, expected: &[u8]) -> Option<()> {
        if self.bytes.get(self.pos..self.pos + expected.len()) == Some(expected) {
            self.pos += expected.len();
            Some(())
        } else {
            None
        }
    }

    fn parse_object(&mut self, depth: usize) -> Option<JsonVal> {
        self.pos += 1; // '{'
        self.skip_ws();
        let mut entries = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(JsonVal::Object(entries));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return None;
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return None;
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            entries.push((key, val));
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    break;
                }
                _ => return None,
            }
        }
        Some(JsonVal::Object(entries))
    }

    fn parse_array(&mut self, depth: usize) -> Option<JsonVal> {
        self.pos += 1; // '['
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(JsonVal::Array(items));
        }
        loop {
            let val = self.parse_value(depth)?;
            items.push(val);
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    break;
                }
                _ => return None,
            }
        }
        Some(JsonVal::Array(items))
    }

    fn parse_string(&mut self) -> Option<String> {
        if self.peek() != Some(b'"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Some(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self.bytes.get(self.pos)?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                return None;
                            }
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return None;
                            }
                            let cp = 0x10000
                                + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                            out.push(char::from_u32(cp)?);
                        } else if (0xDC00..=0xDFFF).contains(&code) {
                            return None;
                        } else {
                            out.push(char::from_u32(code as u32)?);
                        }
                    }
                    _ => return None,
                }
            } else if b < 0x20 {
                return None;
            } else {
                let s = std::str::from_utf8(&self.bytes[self.pos..]).ok()?;
                let ch = s.chars().next()?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        None
    }

    fn parse_hex4(&mut self) -> Option<u16> {
        let slice = self.bytes.get(self.pos..self.pos + 4)?;
        let s = std::str::from_utf8(slice).ok()?;
        let val = u16::from_str_radix(s, 16).ok()?;
        self.pos += 4;
        Some(val)
    }

    fn parse_number(&mut self) -> Option<String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek()? {
            b'0' => self.pos += 1,
            b'1'..=b'9' => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return None,
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return None;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return None;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .ok()
            .map(str::to_string)
    }
}

fn write_json_pretty(val: &JsonVal, indent: usize, out: &mut String) {
    match val {
        JsonVal::Null => out.push_str("null"),
        JsonVal::Bool(true) => out.push_str("true"),
        JsonVal::Bool(false) => out.push_str("false"),
        JsonVal::Number(n) => out.push_str(n),
        JsonVal::Str(s) => write_json_escaped_string(s, out),
        JsonVal::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (idx, item) in items.iter().enumerate() {
                push_indent(indent + 2, out);
                write_json_pretty(item, indent + 2, out);
                if idx + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            push_indent(indent, out);
            out.push(']');
        }
        JsonVal::Object(entries) => {
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            for (idx, (k, v)) in entries.iter().enumerate() {
                push_indent(indent + 2, out);
                write_json_escaped_string(k, out);
                out.push_str(": ");
                write_json_pretty(v, indent + 2, out);
                if idx + 1 < entries.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            push_indent(indent, out);
            out.push('}');
        }
    }
}

fn push_indent(spaces: usize, out: &mut String) {
    for _ in 0..spaces {
        out.push(' ');
    }
}

fn write_json_escaped_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_all_five_case_variants() {
        let cands = evaluate_input("/case hello world");
        let texts: Vec<&str> = cands.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(
            texts,
            vec![
                "helloWorld",
                "HelloWorld",
                "hello_world",
                "hello-world",
                "HELLO_WORLD"
            ]
        );

        let mixed = evaluate_input("/case foo_barBaz");
        let mixed_texts: Vec<&str> = mixed.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(
            mixed_texts,
            vec![
                "fooBarBaz",
                "FooBarBaz",
                "foo_bar_baz",
                "foo-bar-baz",
                "FOO_BAR_BAZ"
            ]
        );

        let acronym = evaluate_input("/case HTTPServerURL");
        assert_eq!(acronym[2].text, "http_server_url");
    }

    #[test]
    fn clipboard_action_pretty_prints_valid_json() {
        let res = TextCaseTools::clipboard_action(
            "format_text".to_string(),
            ClipboardEntry {
                mime_type: "text/plain".to_string(),
                text: Some(r#"{"name":"OmniIME","tags":["wasm","rust"],"ok":true,"n":1.5}"#.to_string()),
                source_app: None,
            },
        );
        assert!(res.success);
        assert_eq!(
            res.updated_text.as_deref(),
            Some(
                "{\n  \"name\": \"OmniIME\",\n  \"tags\": [\n    \"wasm\",\n    \"rust\"\n  ],\n  \"ok\": true,\n  \"n\": 1.5\n}"
            )
        );

        // Invalid JSON falls back to whitespace cleanup without crashing.
        let invalid = TextCaseTools::clipboard_action(
            "format_text".to_string(),
            ClipboardEntry {
                mime_type: "text/plain".to_string(),
                text: Some("{bad json   \n\n\n  line2  ".to_string()),
                source_app: None,
            },
        );
        assert!(invalid.success);
        assert_eq!(invalid.updated_text.as_deref(), Some("{bad json\n\n  line2"));
    }

    #[test]
    fn clipboard_action_cleans_whitespace_and_converts_identifiers() {
        let multi = format_clipboard_text("\n\nfirst line   \r\n\r\n\r\nsecond line\t \n\n");
        assert!(multi.success);
        assert_eq!(
            multi.updated_text.as_deref(),
            Some("first line\n\nsecond line")
        );

        let ident = format_clipboard_text("foo_barBaz");
        assert!(ident.success);
        assert_eq!(ident.updated_text.as_deref(), Some("fooBarBaz"));

        let camel_ident = format_clipboard_text("helloWorldTest");
        assert!(camel_ident.success);
        assert_eq!(camel_ident.updated_text.as_deref(), Some("hello_world_test"));
    }
}
