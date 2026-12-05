//! Command Palette `=` calculator and radix converter Wasm plugin (`omniime:plugin@1.2.0`).

wit_bindgen::generate!({
    path: "../../proto/wit/omniime-plugin.wit",
    world: "omniime-plugin",
});

const PLUGIN_ID: &str = "org.omniime.calc-evaluator";
const MAX_EXPR_LEN: usize = 512;
const MAX_PAREN_DEPTH: usize = 64;

struct CalcEvaluator;

impl Guest for CalcEvaluator {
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

    fn clipboard_action(_action_id: String, _entry: ClipboardEntry) -> ClipboardActionResult {
        ClipboardActionResult {
            success: false,
            updated_text: None,
            message: Some("calc-evaluator does not provide clipboard actions".to_string()),
        }
    }
}

export!(CalcEvaluator);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TargetRadix {
    Auto,
    Dec,
    Hex,
    Bin,
    Oct,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Value {
    Int(i128),
    Float(f64),
}

impl Value {
    fn as_f64(self) -> f64 {
        match self {
            Self::Int(i) => i as f64,
            Self::Float(f) => f,
        }
    }

    fn as_int(self) -> Option<i128> {
        match self {
            Self::Int(i) => Some(i),
            Self::Float(f) => {
                if f.is_finite()
                    && f.fract() == 0.0
                    && f >= (i128::MIN as f64)
                    && f <= (i128::MAX as f64)
                {
                    Some(f as i128)
                } else {
                    None
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(Value),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Power,
    BitAnd,
    BitOr,
    BitXor,
    BitNot,
    Shl,
    Shr,
    LParen,
    RParen,
}

/// Evaluates a `=`-prefixed expression and returns ranked candidate representations.
pub fn evaluate_input(raw_input: &str) -> Vec<Candidate> {
    let trimmed = raw_input.trim();
    let Some(expr_part) = trimmed.strip_prefix('=') else {
        return Vec::new();
    };
    let expr = expr_part.trim();
    if expr.is_empty() || expr == "?" || expr.eq_ignore_ascii_case("help") {
        return vec![Candidate {
            text: "=".to_string(),
            comment: Some(
                "计算器用法: =2*(3+4)、=bin(42) 或 =255 -> hex / bin / oct".to_string(),
            ),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: 60,
            is_pending: false,
        }];
    }
    if expr.len() > MAX_EXPR_LEN {
        return Vec::new();
    }

    let (clean_expr, target_radix) = extract_target_radix(expr);
    let Ok(tokens) = tokenize(clean_expr) else {
        return Vec::new();
    };
    if tokens.is_empty() {
        return Vec::new();
    }

    let mut parser = Parser {
        tokens: &tokens,
        pos: 0,
        depth: 0,
    };
    let Ok(value) = parser.parse_expr() else {
        return Vec::new();
    };
    if parser.pos != tokens.len() {
        return Vec::new();
    }

    format_candidates(clean_expr, value, target_radix)
}

fn extract_target_radix(expr: &str) -> (&str, TargetRadix) {
    let lower = expr.to_ascii_lowercase();
    for sep in ["->", " in ", " to "] {
        if let Some(idx) = lower.rfind(sep) {
            let lhs = expr[..idx].trim();
            let rhs = lower[idx + sep.len()..].trim();
            let radix = match rhs {
                "hex" | "0x" | "16" => Some(TargetRadix::Hex),
                "bin" | "0b" | "2" => Some(TargetRadix::Bin),
                "oct" | "0o" | "8" => Some(TargetRadix::Oct),
                "dec" | "10" => Some(TargetRadix::Dec),
                _ => None,
            };
            if let Some(r) = radix {
                if !lhs.is_empty() {
                    return (lhs, r);
                }
            }
        }
    }
    (expr, TargetRadix::Auto)
}

fn tokenize(input: &str) -> Result<Vec<Token>, ()> {
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut tokens = Vec::new();

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        match b {
            b'+' => {
                tokens.push(Token::Plus);
                i += 1;
            }
            b'-' => {
                tokens.push(Token::Minus);
                i += 1;
            }
            b'*' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                    tokens.push(Token::Power);
                    i += 2;
                } else {
                    tokens.push(Token::Star);
                    i += 1;
                }
            }
            b'/' => {
                tokens.push(Token::Slash);
                i += 1;
            }
            b'%' => {
                tokens.push(Token::Percent);
                i += 1;
            }
            b'&' => {
                tokens.push(Token::BitAnd);
                i += 1;
            }
            b'|' => {
                tokens.push(Token::BitOr);
                i += 1;
            }
            b'^' => {
                tokens.push(Token::BitXor);
                i += 1;
            }
            b'~' => {
                tokens.push(Token::BitNot);
                i += 1;
            }
            b'<' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'<' {
                    tokens.push(Token::Shl);
                    i += 2;
                } else {
                    return Err(());
                }
            }
            b'>' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'>' {
                    tokens.push(Token::Shr);
                    i += 2;
                } else {
                    return Err(());
                }
            }
            b'(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            b')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            b'0'..=b'9' | b'.' => {
                let (tok, next_i) = parse_number(input, i)?;
                tokens.push(tok);
                i = next_i;
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                tokens.push(Token::Ident(input[start..i].to_ascii_lowercase()));
            }
            _ => return Err(()),
        }
    }

    Ok(tokens)
}

fn parse_number(input: &str, start: usize) -> Result<(Token, usize), ()> {
    let bytes = input.as_bytes();
    if start + 2 <= bytes.len() && bytes[start] == b'0' {
        let prefix = bytes[start + 1];
        if matches!(prefix, b'x' | b'X' | b'b' | b'B' | b'o' | b'O') {
            let radix = match prefix {
                b'x' | b'X' => 16,
                b'b' | b'B' => 2,
                _ => 8,
            };
            let mut i = start + 2;
            let mut digits = String::new();
            while i < bytes.len() {
                let c = bytes[i];
                if c == b'_' {
                    i += 1;
                    continue;
                }
                if (c as char).is_digit(radix) {
                    digits.push(c as char);
                    i += 1;
                } else {
                    break;
                }
            }
            if digits.is_empty() {
                return Err(());
            }
            let val = i128::from_str_radix(&digits, radix).map_err(|_| ())?;
            return Ok((Token::Num(Value::Int(val)), i));
        }
    }

    let mut i = start;
    let mut has_dot = false;
    let mut has_exp = false;
    let mut cleaned = String::new();

    while i < bytes.len() {
        let c = bytes[i];
        if c == b'_' {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() {
            cleaned.push(c as char);
            i += 1;
        } else if c == b'.' && !has_dot && !has_exp {
            has_dot = true;
            cleaned.push('.');
            i += 1;
        } else if (c == b'e' || c == b'E') && !has_exp && !cleaned.is_empty() {
            has_exp = true;
            cleaned.push('e');
            i += 1;
            if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
                cleaned.push(bytes[i] as char);
                i += 1;
            }
        } else {
            break;
        }
    }

    if cleaned.is_empty() || cleaned == "." {
        return Err(());
    }

    if !has_dot && !has_exp {
        let val = cleaned.parse::<i128>().map_err(|_| ())?;
        Ok((Token::Num(Value::Int(val)), i))
    } else {
        let val = cleaned.parse::<f64>().map_err(|_| ())?;
        if !val.is_finite() {
            return Err(());
        }
        Ok((Token::Num(Value::Float(val)), i))
    }
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let tok = self.tokens.get(self.pos).cloned();
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn parse_expr(&mut self) -> Result<Value, ()> {
        self.parse_bitor()
    }

    fn parse_bitor(&mut self) -> Result<Value, ()> {
        let mut lhs = self.parse_bitxor()?;
        while matches!(self.peek(), Some(Token::BitOr)) {
            self.next();
            let rhs = self.parse_bitxor()?;
            lhs = Value::Int(lhs.as_int().ok_or(())? | rhs.as_int().ok_or(())?);
        }
        Ok(lhs)
    }

    fn parse_bitxor(&mut self) -> Result<Value, ()> {
        let mut lhs = self.parse_bitand()?;
        while matches!(self.peek(), Some(Token::BitXor)) {
            self.next();
            let rhs = self.parse_bitand()?;
            lhs = Value::Int(lhs.as_int().ok_or(())? ^ rhs.as_int().ok_or(())?);
        }
        Ok(lhs)
    }

    fn parse_bitand(&mut self) -> Result<Value, ()> {
        let mut lhs = self.parse_shift()?;
        while matches!(self.peek(), Some(Token::BitAnd)) {
            self.next();
            let rhs = self.parse_shift()?;
            lhs = Value::Int(lhs.as_int().ok_or(())? & rhs.as_int().ok_or(())?);
        }
        Ok(lhs)
    }

    fn parse_shift(&mut self) -> Result<Value, ()> {
        let mut lhs = self.parse_add()?;
        while let Some(op) = self.peek().cloned() {
            match op {
                Token::Shl | Token::Shr => {
                    self.next();
                    let rhs = self.parse_add()?;
                    let a = lhs.as_int().ok_or(())?;
                    let b = rhs.as_int().ok_or(())?;
                    if !(0..128).contains(&b) {
                        return Err(());
                    }
                    let shift = b as u32;
                    lhs = match op {
                        Token::Shl => Value::Int(a.checked_shl(shift).ok_or(())?),
                        Token::Shr => Value::Int(a.checked_shr(shift).ok_or(())?),
                        _ => unreachable!(),
                    };
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_add(&mut self) -> Result<Value, ()> {
        let mut lhs = self.parse_mul()?;
        while let Some(op) = self.peek().cloned() {
            match op {
                Token::Plus => {
                    self.next();
                    let rhs = self.parse_mul()?;
                    lhs = match (lhs, rhs) {
                        (Value::Int(a), Value::Int(b)) => match a.checked_add(b) {
                            Some(sum) => Value::Int(sum),
                            None => Value::Float((a as f64) + (b as f64)),
                        },
                        _ => {
                            let v = lhs.as_f64() + rhs.as_f64();
                            if !v.is_finite() {
                                return Err(());
                            }
                            Value::Float(v)
                        }
                    };
                }
                Token::Minus => {
                    self.next();
                    let rhs = self.parse_mul()?;
                    lhs = match (lhs, rhs) {
                        (Value::Int(a), Value::Int(b)) => match a.checked_sub(b) {
                            Some(diff) => Value::Int(diff),
                            None => Value::Float((a as f64) - (b as f64)),
                        },
                        _ => {
                            let v = lhs.as_f64() - rhs.as_f64();
                            if !v.is_finite() {
                                return Err(());
                            }
                            Value::Float(v)
                        }
                    };
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self) -> Result<Value, ()> {
        let mut lhs = self.parse_power()?;
        while let Some(op) = self.peek().cloned() {
            match op {
                Token::Star => {
                    self.next();
                    let rhs = self.parse_power()?;
                    lhs = match (lhs, rhs) {
                        (Value::Int(a), Value::Int(b)) => match a.checked_mul(b) {
                            Some(prod) => Value::Int(prod),
                            None => Value::Float((a as f64) * (b as f64)),
                        },
                        _ => {
                            let v = lhs.as_f64() * rhs.as_f64();
                            if !v.is_finite() {
                                return Err(());
                            }
                            Value::Float(v)
                        }
                    };
                }
                Token::Slash => {
                    self.next();
                    let rhs = self.parse_power()?;
                    lhs = match (lhs, rhs) {
                        (Value::Int(a), Value::Int(b)) => {
                            if b == 0 {
                                return Err(());
                            }
                            if a % b == 0 {
                                Value::Int(a.checked_div(b).ok_or(())?)
                            } else {
                                Value::Float((a as f64) / (b as f64))
                            }
                        }
                        _ => {
                            let d = rhs.as_f64();
                            if d == 0.0 {
                                return Err(());
                            }
                            let v = lhs.as_f64() / d;
                            if !v.is_finite() {
                                return Err(());
                            }
                            Value::Float(v)
                        }
                    };
                }
                Token::Percent => {
                    self.next();
                    let rhs = self.parse_power()?;
                    lhs = match (lhs, rhs) {
                        (Value::Int(a), Value::Int(b)) => {
                            if b == 0 {
                                return Err(());
                            }
                            Value::Int(a.checked_rem(b).ok_or(())?)
                        }
                        _ => {
                            let d = rhs.as_f64();
                            if d == 0.0 {
                                return Err(());
                            }
                            let v = lhs.as_f64() % d;
                            if !v.is_finite() {
                                return Err(());
                            }
                            Value::Float(v)
                        }
                    };
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_power(&mut self) -> Result<Value, ()> {
        let base = self.parse_unary()?;
        if matches!(self.peek(), Some(Token::Power)) {
            self.next();
            let exp = self.parse_power()?;
            return match (base, exp) {
                (Value::Int(a), Value::Int(b)) if (0..=127).contains(&b) => {
                    match a.checked_pow(b as u32) {
                        Some(p) => Ok(Value::Int(p)),
                        None => {
                            let v = (a as f64).powf(b as f64);
                            if v.is_finite() {
                                Ok(Value::Float(v))
                            } else {
                                Err(())
                            }
                        }
                    }
                }
                _ => {
                    let v = base.as_f64().powf(exp.as_f64());
                    if v.is_finite() {
                        Ok(Value::Float(v))
                    } else {
                        Err(())
                    }
                }
            };
        }
        Ok(base)
    }

    fn parse_unary(&mut self) -> Result<Value, ()> {
        match self.peek().cloned() {
            Some(Token::Plus) => {
                self.next();
                self.parse_unary()
            }
            Some(Token::Minus) => {
                self.next();
                match self.parse_unary()? {
                    Value::Int(i) => Ok(i
                        .checked_neg()
                        .map(Value::Int)
                        .unwrap_or(Value::Float(-(i as f64)))),
                    Value::Float(f) => Ok(Value::Float(-f)),
                }
            }
            Some(Token::BitNot) => {
                self.next();
                let v = self.parse_unary()?.as_int().ok_or(())?;
                Ok(Value::Int(!v))
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<Value, ()> {
        match self.next() {
            Some(Token::Num(v)) => Ok(v),
            Some(Token::LParen) => {
                if self.depth >= MAX_PAREN_DEPTH {
                    return Err(());
                }
                self.depth += 1;
                let inner = self.parse_expr()?;
                self.depth -= 1;
                match self.next() {
                    Some(Token::RParen) => Ok(inner),
                    _ => Err(()),
                }
            }
            Some(Token::Ident(name)) => match name.as_str() {
                "pi" => Ok(Value::Float(core::f64::consts::PI)),
                "e" => Ok(Value::Float(core::f64::consts::E)),
                "hex" | "bin" | "oct" | "dec" | "abs" | "sqrt" => {
                    if !matches!(self.next(), Some(Token::LParen)) {
                        return Err(());
                    }
                    if self.depth >= MAX_PAREN_DEPTH {
                        return Err(());
                    }
                    self.depth += 1;
                    let arg = self.parse_expr()?;
                    self.depth -= 1;
                    if !matches!(self.next(), Some(Token::RParen)) {
                        return Err(());
                    }
                    match name.as_str() {
                        "abs" => match arg {
                            Value::Int(i) => Ok(i
                                .checked_abs()
                                .map(Value::Int)
                                .unwrap_or(Value::Float((i as f64).abs()))),
                            Value::Float(f) => Ok(Value::Float(f.abs())),
                        },
                        "sqrt" => {
                            let s = arg.as_f64().sqrt();
                            if s.is_finite() {
                                Ok(Value::Float(s))
                            } else {
                                Err(())
                            }
                        }
                        _ => Ok(arg),
                    }
                }
                _ => Err(()),
            },
            _ => Err(()),
        }
    }
}

fn format_float(v: f64) -> String {
    if v == 0.0 {
        return "0".to_string();
    }
    if v.fract() == 0.0 && v.abs() < 1e15 {
        return format!("{v:.0}");
    }
    let s = format!("{v:.10}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

fn format_hex(v: i128) -> String {
    if v < 0 {
        format!("-0x{:x}", v.unsigned_abs())
    } else {
        format!("0x{v:x}")
    }
}

fn format_bin(v: i128) -> String {
    if v < 0 {
        format!("-0b{:b}", v.unsigned_abs())
    } else {
        format!("0b{v:b}")
    }
}

fn format_oct(v: i128) -> String {
    if v < 0 {
        format!("-0o{:o}", v.unsigned_abs())
    } else {
        format!("0o{v:o}")
    }
}

fn format_candidates(expr: &str, value: Value, target_radix: TargetRadix) -> Vec<Candidate> {
    let mut out = Vec::new();
    let explicit_fn_radix = {
        let lower = expr.trim().to_ascii_lowercase();
        if lower.starts_with("hex(") {
            Some(TargetRadix::Hex)
        } else if lower.starts_with("bin(") {
            Some(TargetRadix::Bin)
        } else if lower.starts_with("oct(") {
            Some(TargetRadix::Oct)
        } else if lower.starts_with("dec(") {
            Some(TargetRadix::Dec)
        } else {
            None
        }
    };

    let effective_radix = if target_radix != TargetRadix::Auto {
        target_radix
    } else {
        explicit_fn_radix.unwrap_or(TargetRadix::Auto)
    };

    match value.as_int() {
        Some(int_val) => {
            let dec_str = int_val.to_string();
            let hex_str = format_hex(int_val);
            let bin_str = format_bin(int_val);
            let oct_str = format_oct(int_val);

            match effective_radix {
                TargetRadix::Hex => {
                    out.push(Candidate {
                        text: hex_str,
                        comment: Some(format!("hex (dec: {dec_str})")),
                        source_plugin: PLUGIN_ID.to_string(),
                        priority_boost: 100,
                        is_pending: false,
                    });
                }
                TargetRadix::Bin => {
                    out.push(Candidate {
                        text: bin_str,
                        comment: Some(format!("bin (dec: {dec_str})")),
                        source_plugin: PLUGIN_ID.to_string(),
                        priority_boost: 100,
                        is_pending: false,
                    });
                }
                TargetRadix::Oct => {
                    out.push(Candidate {
                        text: oct_str,
                        comment: Some(format!("oct (dec: {dec_str})")),
                        source_plugin: PLUGIN_ID.to_string(),
                        priority_boost: 100,
                        is_pending: false,
                    });
                }
                TargetRadix::Dec => {
                    out.push(Candidate {
                        text: dec_str,
                        comment: Some(format!("dec ({hex_str})")),
                        source_plugin: PLUGIN_ID.to_string(),
                        priority_boost: 100,
                        is_pending: false,
                    });
                }
                TargetRadix::Auto => {
                    out.push(Candidate {
                        text: dec_str,
                        comment: Some(format!("= {expr} | {hex_str}")),
                        source_plugin: PLUGIN_ID.to_string(),
                        priority_boost: 100,
                        is_pending: false,
                    });
                    out.push(Candidate {
                        text: hex_str,
                        comment: Some("hex".to_string()),
                        source_plugin: PLUGIN_ID.to_string(),
                        priority_boost: 90,
                        is_pending: false,
                    });
                    if int_val.unsigned_abs() <= (u64::MAX as u128) {
                        out.push(Candidate {
                            text: bin_str,
                            comment: Some("bin".to_string()),
                            source_plugin: PLUGIN_ID.to_string(),
                            priority_boost: 80,
                            is_pending: false,
                        });
                    }
                }
            }
        }
        None => {
            if effective_radix == TargetRadix::Auto || effective_radix == TargetRadix::Dec {
                out.push(Candidate {
                    text: format_float(value.as_f64()),
                    comment: Some(format!("= {expr}")),
                    source_plugin: PLUGIN_ID.to_string(),
                    priority_boost: 100,
                    is_pending: false,
                });
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::evaluate_input;

    #[test]
    fn arithmetic_and_parentheses() {
        let res = evaluate_input("=1024*64/8");
        assert_eq!(res[0].text, "8192");
        assert_eq!(res[1].text, "0x2000");

        let res2 = evaluate_input("=(2 + 3) * (4 - 1) / 3");
        assert_eq!(res2[0].text, "5");

        let float_res = evaluate_input("=10 / 4");
        assert_eq!(float_res[0].text, "2.5");
    }

    #[test]
    fn bitwise_and_radix_conversions() {
        let bit = evaluate_input("=(0xff & 0x0f) | (1 << 4)");
        assert_eq!(bit[0].text, "31");
        assert_eq!(bit[1].text, "0x1f");
        assert_eq!(bit[2].text, "0b11111");

        let xor = evaluate_input("=0b1010 ^ 0b1100");
        assert_eq!(xor[0].text, "6");

        let conv = evaluate_input("=255 -> hex");
        assert_eq!(conv.len(), 1);
        assert_eq!(conv[0].text, "0xff");

        let conv_bin = evaluate_input("=bin(42)");
        assert_eq!(conv_bin[0].text, "0b101010");
    }

    #[test]
    fn handles_invalid_or_non_calc_inputs_gracefully() {
        assert!(evaluate_input("nihao").is_empty());
        assert_eq!(evaluate_input("=").len(), 1);
        assert!(evaluate_input("=?")
            .first()
            .and_then(|c| c.comment.as_deref())
            .is_some_and(|m| m.contains("-> hex")));
        assert!(evaluate_input("=1/0").is_empty());
        assert!(evaluate_input("=(1+2").is_empty());
    }
}
