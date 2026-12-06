//! Command Palette & clipboard action unit/color converter Wasm plugin (`omniime:plugin@1.2.0`).

#![allow(clippy::too_many_arguments)]

wit_bindgen::generate!({
    path: "../../proto/wit/omniime-plugin.wit",
    world: "omniime-plugin",
});

const PLUGIN_ID: &str = "org.omniime.unit-converter";

struct UnitConverter;

impl Guest for UnitConverter {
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
        if !matches!(action_id.as_str(), "" | "convert") {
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

        let candidates = convert_expression(raw_text.trim());
        let Some(first) = candidates.first() else {
            return ClipboardActionResult {
                success: false,
                updated_text: None,
                message: Some("未识别到可换算的单位或 CSS 颜色".to_string()),
            };
        };

        let summary = candidates
            .iter()
            .take(3)
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>()
            .join(" | ");

        ClipboardActionResult {
            success: true,
            updated_text: Some(first.text.clone()),
            message: Some(format!("已换算: {summary}")),
        }
    }
}

export!(UnitConverter);

/// Evaluates `/u ...` or `/unit ...` input into candidate suggestions.
pub fn evaluate_input(raw_input: &str) -> Vec<Candidate> {
    let trimmed = raw_input.trim();
    let rest = if let Some(r) = strip_command_prefix(trimmed, "/unit") {
        r
    } else if let Some(r) = strip_command_prefix(trimmed, "/u") {
        r
    } else {
        return Vec::new();
    };

    let expr = rest.trim();
    if expr.is_empty() || expr == "?" || expr.eq_ignore_ascii_case("help") {
        return vec![Candidate {
            text: "/u ".to_string(),
            comment: Some(
                "单位/颜色换算: /u 100km to mi | /u 72F | /u 16GiB to GB | /u #ff6600 | /u rgb(255,102,0)"
                    .to_string(),
            ),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: 60,
            is_pending: false,
        }];
    }

    convert_expression(expr)
}

fn strip_command_prefix<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = input.strip_prefix(prefix)?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest)
    } else {
        None
    }
}

/// Converts a unit expression or CSS color string into ranked candidates.
pub fn convert_expression(expr: &str) -> Vec<Candidate> {
    let trimmed = expr.trim();
    if trimmed.is_empty() || trimmed.len() > 256 {
        return Vec::new();
    }

    if let Some(cands) = try_convert_color(trimmed) {
        return cands;
    }

    if let Some(cands) = try_convert_units(trimmed) {
        return cands;
    }

    Vec::new()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnitCategory {
    Length,
    Mass,
    Temperature,
    DataSize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnitKind {
    // Length (base: meter)
    Mm,
    Cm,
    M,
    Km,
    In,
    Ft,
    Mi,
    // Mass (base: gram)
    G,
    Kg,
    Lb,
    Oz,
    // Temperature
    Celsius,
    Fahrenheit,
    Kelvin,
    // Data size (base: byte)
    B,
    Kb,
    Mb,
    Gb,
    Tb,
    KiB,
    MiB,
    GiB,
    TiB,
}

impl UnitKind {
    fn category(self) -> UnitCategory {
        match self {
            Self::Mm | Self::Cm | Self::M | Self::Km | Self::In | Self::Ft | Self::Mi => {
                UnitCategory::Length
            }
            Self::G | Self::Kg | Self::Lb | Self::Oz => UnitCategory::Mass,
            Self::Celsius | Self::Fahrenheit | Self::Kelvin => UnitCategory::Temperature,
            Self::B
            | Self::Kb
            | Self::Mb
            | Self::Gb
            | Self::Tb
            | Self::KiB
            | Self::MiB
            | Self::GiB
            | Self::TiB => UnitCategory::DataSize,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Mm => "mm",
            Self::Cm => "cm",
            Self::M => "m",
            Self::Km => "km",
            Self::In => "in",
            Self::Ft => "ft",
            Self::Mi => "mi",
            Self::G => "g",
            Self::Kg => "kg",
            Self::Lb => "lb",
            Self::Oz => "oz",
            Self::Celsius => "°C",
            Self::Fahrenheit => "°F",
            Self::Kelvin => "K",
            Self::B => "B",
            Self::Kb => "KB",
            Self::Mb => "MB",
            Self::Gb => "GB",
            Self::Tb => "TB",
            Self::KiB => "KiB",
            Self::MiB => "MiB",
            Self::GiB => "GiB",
            Self::TiB => "TiB",
        }
    }

    fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        let lower = trimmed.to_ascii_lowercase();
        match lower.as_str() {
            "mm" | "millimeter" | "millimeters" => Some(Self::Mm),
            "cm" | "centimeter" | "centimeters" => Some(Self::Cm),
            "m" | "meter" | "meters" => Some(Self::M),
            "km" | "kilometer" | "kilometers" => Some(Self::Km),
            "in" | "inch" | "inches" => Some(Self::In),
            "ft" | "foot" | "feet" => Some(Self::Ft),
            "mi" | "mile" | "miles" => Some(Self::Mi),

            "g" | "gram" | "grams" => Some(Self::G),
            "kg" | "kilogram" | "kilograms" => Some(Self::Kg),
            "lb" | "lbs" | "pound" | "pounds" => Some(Self::Lb),
            "oz" | "ounce" | "ounces" => Some(Self::Oz),

            "c" | "°c" | "℃" | "celsius" => Some(Self::Celsius),
            "f" | "°f" | "℉" | "fahrenheit" => Some(Self::Fahrenheit),
            "k" | "kelvin" => Some(Self::Kelvin),

            "b" | "byte" | "bytes" => Some(Self::B),
            "kb" => Some(Self::Kb),
            "mb" => Some(Self::Mb),
            "gb" => Some(Self::Gb),
            "tb" => Some(Self::Tb),
            "kib" => Some(Self::KiB),
            "mib" => Some(Self::MiB),
            "gib" => Some(Self::GiB),
            "tib" => Some(Self::TiB),
            _ => None,
        }
    }

    fn factor_to_base(self) -> f64 {
        match self {
            Self::Mm => 0.001,
            Self::Cm => 0.01,
            Self::M => 1.0,
            Self::Km => 1000.0,
            Self::In => 0.0254,
            Self::Ft => 0.3048,
            Self::Mi => 1609.344,

            Self::G => 1.0,
            Self::Kg => 1000.0,
            Self::Lb => 453.59237,
            Self::Oz => 28.349523125,

            Self::B => 1.0,
            Self::Kb => 1_000.0,
            Self::Mb => 1_000_000.0,
            Self::Gb => 1_000_000_000.0,
            Self::Tb => 1_000_000_000_000.0,
            Self::KiB => 1024.0,
            Self::MiB => 1024.0 * 1024.0,
            Self::GiB => 1024.0 * 1024.0 * 1024.0,
            Self::TiB => 1024.0 * 1024.0 * 1024.0 * 1024.0,

            Self::Celsius | Self::Fahrenheit | Self::Kelvin => 1.0,
        }
    }

    fn default_targets(self) -> &'static [Self] {
        match self {
            Self::Mm => &[Self::Cm, Self::M, Self::In],
            Self::Cm => &[Self::M, Self::Mm, Self::In],
            Self::M => &[Self::Cm, Self::Km, Self::Ft, Self::In],
            Self::Km => &[Self::Mi, Self::M, Self::Ft],
            Self::In => &[Self::Cm, Self::Mm, Self::Ft],
            Self::Ft => &[Self::M, Self::Cm, Self::In],
            Self::Mi => &[Self::Km, Self::M, Self::Ft],

            Self::G => &[Self::Oz, Self::Kg, Self::Lb],
            Self::Kg => &[Self::Lb, Self::G, Self::Oz],
            Self::Lb => &[Self::Kg, Self::G, Self::Oz],
            Self::Oz => &[Self::G, Self::Lb, Self::Kg],

            Self::Celsius => &[Self::Fahrenheit, Self::Kelvin],
            Self::Fahrenheit => &[Self::Celsius, Self::Kelvin],
            Self::Kelvin => &[Self::Celsius, Self::Fahrenheit],

            Self::B => &[Self::KiB, Self::Kb],
            Self::Kb => &[Self::KiB, Self::B, Self::Mb],
            Self::Mb => &[Self::MiB, Self::Gb, Self::Kb],
            Self::Gb => &[Self::GiB, Self::Mb, Self::Tb],
            Self::Tb => &[Self::TiB, Self::Gb],
            Self::KiB => &[Self::Kb, Self::B, Self::MiB],
            Self::MiB => &[Self::Mb, Self::GiB, Self::KiB],
            Self::GiB => &[Self::Gb, Self::MiB, Self::TiB],
            Self::TiB => &[Self::Tb, Self::GiB],
        }
    }
}

fn split_target_clause(expr: &str) -> (&str, Option<&str>) {
    let lower = expr.to_ascii_lowercase();
    for sep in ["->", " to ", " in ", " as "] {
        if let Some(idx) = lower.rfind(sep) {
            let lhs = expr[..idx].trim();
            let rhs = expr[idx + sep.len()..].trim();
            if !lhs.is_empty() && !rhs.is_empty() {
                return (lhs, Some(rhs));
            }
        }
    }
    (expr, None)
}

fn try_convert_units(expr: &str) -> Option<Vec<Candidate>> {
    let (lhs, target_raw) = split_target_clause(expr);
    let (val, src_unit) = parse_value_and_unit(lhs)?;

    let targets: Vec<UnitKind> = if let Some(traw) = target_raw {
        let target_unit = UnitKind::parse(traw)?;
        if target_unit.category() != src_unit.category() {
            return None;
        }
        vec![target_unit]
    } else {
        src_unit.default_targets().to_vec()
    };

    let src_fmt = format_number(val);
    let mut out = Vec::with_capacity(targets.len());
    for (idx, &dst) in targets.iter().enumerate() {
        let converted = convert_unit_value(val, src_unit, dst)?;
        let dst_fmt = format_number(converted);
        let text = if dst == UnitKind::Kelvin || !dst.label().starts_with('°') {
            format!("{dst_fmt} {}", dst.label())
        } else {
            format!("{dst_fmt}{}", dst.label())
        };
        let src_disp = if !src_unit.label().starts_with('°') {
            format!("{src_fmt} {}", src_unit.label())
        } else {
            format!("{src_fmt}{}", src_unit.label())
        };
        out.push(Candidate {
            text,
            comment: Some(format!("{src_disp} = {dst_fmt} {}", dst.label())),
            source_plugin: PLUGIN_ID.to_string(),
            priority_boost: 100 - (idx as i32) * 10,
            is_pending: false,
        });
    }
    Some(out)
}

fn parse_value_and_unit(input: &str) -> Option<(f64, UnitKind)> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }

    let bytes = s.as_bytes();
    let mut i = 0;
    if bytes[i] == b'+' || bytes[i] == b'-' {
        i += 1;
    }
    let mut has_digit = false;
    let mut has_dot = false;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_digit() {
            has_digit = true;
            i += 1;
        } else if b == b'.' && !has_dot {
            has_dot = true;
            i += 1;
        } else {
            break;
        }
    }
    if !has_digit {
        return None;
    }

    // Support scientific notation only if followed by sign/digit (not 'e' unit).
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut j = i + 1;
        if j < bytes.len() && (bytes[j] == b'+' || bytes[j] == b'-') {
            j += 1;
        }
        if j < bytes.len() && bytes[j].is_ascii_digit() {
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            i = j;
        }
    }

    let num_str = &s[..i];
    let unit_str = s[i..].trim();
    if unit_str.is_empty() {
        return None;
    }

    let val: f64 = num_str.parse().ok()?;
    if !val.is_finite() {
        return None;
    }
    let unit = UnitKind::parse(unit_str)?;
    Some((val, unit))
}

fn convert_unit_value(val: f64, from: UnitKind, to: UnitKind) -> Option<f64> {
    if from.category() != to.category() {
        return None;
    }
    if from == to {
        return Some(val);
    }

    let out = match from.category() {
        UnitCategory::Temperature => {
            let celsius = match from {
                UnitKind::Celsius => val,
                UnitKind::Fahrenheit => (val - 32.0) * 5.0 / 9.0,
                UnitKind::Kelvin => val - 273.15,
                _ => return None,
            };
            match to {
                UnitKind::Celsius => celsius,
                UnitKind::Fahrenheit => celsius * 9.0 / 5.0 + 32.0,
                UnitKind::Kelvin => celsius + 273.15,
                _ => return None,
            }
        }
        _ => val * from.factor_to_base() / to.factor_to_base(),
    };

    if out.is_finite() {
        Some(out)
    } else {
        None
    }
}

fn format_number(v: f64) -> String {
    let v = if v.abs() < 1e-12 { 0.0 } else { v };
    if (v - v.round()).abs() < 1e-9 && v.abs() < 1e15 {
        return format!("{:.0}", v.round());
    }
    let abs = v.abs();
    let decimals = if abs >= 1000.0 {
        4
    } else if abs >= 1.0 {
        6
    } else if abs >= 0.001 {
        8
    } else {
        10
    };
    let s = format!("{v:.decimals$}");
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColorInputFormat {
    Hex,
    Rgb,
    Hsl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColorTarget {
    Hex,
    Rgb,
    Hsl,
}

fn parse_color_target(raw: &str) -> Option<ColorTarget> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "hex" | "#" => Some(ColorTarget::Hex),
        "rgb" => Some(ColorTarget::Rgb),
        "hsl" => Some(ColorTarget::Hsl),
        _ => None,
    }
}

fn try_convert_color(expr: &str) -> Option<Vec<Candidate>> {
    let (lhs, target_raw) = split_target_clause(expr);
    let target = match target_raw {
        Some(t) => Some(parse_color_target(t)?),
        None => None,
    };

    let (rgb, input_fmt) = parse_css_color(lhs)?;
    let hex_str = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
    let rgb_str = format!("rgb({}, {}, {})", rgb[0], rgb[1], rgb[2]);
    let (h, s, l) = rgb_to_hsl(rgb[0], rgb[1], rgb[2]);
    let hsl_str = format!("hsl({h}, {s}%, {l}%)");

    let mut out = Vec::new();
    match target {
        Some(ColorTarget::Hex) => {
            out.push(make_color_candidate(hex_str, format!("HEX | {rgb_str}"), 100));
        }
        Some(ColorTarget::Rgb) => {
            out.push(make_color_candidate(rgb_str, format!("RGB | {hex_str}"), 100));
        }
        Some(ColorTarget::Hsl) => {
            out.push(make_color_candidate(hsl_str, format!("HSL | {hex_str}"), 100));
        }
        None => match input_fmt {
            ColorInputFormat::Hex => {
                out.push(make_color_candidate(rgb_str, format!("RGB | {hex_str}"), 100));
                out.push(make_color_candidate(hsl_str, format!("HSL | {hex_str}"), 90));
            }
            ColorInputFormat::Rgb => {
                out.push(make_color_candidate(hex_str, format!("HEX | {rgb_str}"), 100));
                out.push(make_color_candidate(hsl_str, format!("HSL | {rgb_str}"), 90));
            }
            ColorInputFormat::Hsl => {
                out.push(make_color_candidate(hex_str, format!("HEX | {hsl_str}"), 100));
                out.push(make_color_candidate(rgb_str, format!("RGB | {hsl_str}"), 90));
            }
        },
    }
    Some(out)
}

fn make_color_candidate(text: String, comment: String, priority_boost: i32) -> Candidate {
    Candidate {
        text,
        comment: Some(comment),
        source_plugin: PLUGIN_ID.to_string(),
        priority_boost,
        is_pending: false,
    }
}

fn parse_css_color(input: &str) -> Option<([u8; 3], ColorInputFormat)> {
    let s = input.trim();
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 3 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            let bytes = hex.as_bytes();
            let r = u8::from_str_radix(std::str::from_utf8(&[bytes[0], bytes[0]]).ok()?, 16).ok()?;
            let g = u8::from_str_radix(std::str::from_utf8(&[bytes[1], bytes[1]]).ok()?, 16).ok()?;
            let b = u8::from_str_radix(std::str::from_utf8(&[bytes[2], bytes[2]]).ok()?, 16).ok()?;
            return Some(([r, g, b], ColorInputFormat::Hex));
        }
        if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            return Some(([r, g, b], ColorInputFormat::Hex));
        }
        return None;
    }

    let lower = s.to_ascii_lowercase();
    if let Some(inner) = lower
        .strip_prefix("rgb(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split([',', ' ']).filter(|p| !p.is_empty()).collect();
        if parts.len() != 3 {
            return None;
        }
        let r: u8 = parts[0].parse().ok()?;
        let g: u8 = parts[1].parse().ok()?;
        let b: u8 = parts[2].parse().ok()?;
        return Some(([r, g, b], ColorInputFormat::Rgb));
    }

    if let Some(inner) = lower
        .strip_prefix("hsl(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split([',', ' ']).filter(|p| !p.is_empty()).collect();
        if parts.len() != 3 {
            return None;
        }
        let h_str = parts[0].strip_suffix("deg").unwrap_or(parts[0]);
        let s_str = parts[1].strip_suffix('%').unwrap_or(parts[1]);
        let l_str = parts[2].strip_suffix('%').unwrap_or(parts[2]);

        let h: f64 = h_str.parse().ok()?;
        let sat: f64 = s_str.parse().ok()?;
        let lit: f64 = l_str.parse().ok()?;
        if !h.is_finite()
            || !sat.is_finite()
            || !lit.is_finite()
            || !(0.0..=100.0).contains(&sat)
            || !(0.0..=100.0).contains(&lit)
        {
            return None;
        }
        let rgb = hsl_to_rgb(h, sat / 100.0, lit / 100.0);
        return Some((rgb, ColorInputFormat::Hsl));
    }

    None
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (u16, u8, u8) {
    let rf = r as f64 / 255.0;
    let gf = g as f64 / 255.0;
    let bf = b as f64 / 255.0;

    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) / 2.0;
    let d = max - min;

    if d < 1e-9 {
        return (0, 0, (l * 100.0).round() as u8);
    }

    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };

    let mut h = if (max - rf).abs() < 1e-12 {
        (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
    } else if (max - gf).abs() < 1e-12 {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    };
    h *= 60.0;

    let h_round = (h.round() as u16) % 360;
    let s_round = (s * 100.0).round().clamp(0.0, 100.0) as u8;
    let l_round = (l * 100.0).round().clamp(0.0, 100.0) as u8;
    (h_round, s_round, l_round)
}

fn hsl_to_rgb(h_deg: f64, s: f64, l: f64) -> [u8; 3] {
    if s <= 0.0 {
        let v = (l * 255.0).round().clamp(0.0, 255.0) as u8;
        return [v, v, v];
    }

    let h = h_deg.rem_euclid(360.0) / 360.0;
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;

    let hue_to_rgb = |t: f64| -> f64 {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };

    let r = (hue_to_rgb(h + 1.0 / 3.0) * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = (hue_to_rgb(h) * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = (hue_to_rgb(h - 1.0 / 3.0) * 255.0).round().clamp(0.0, 255.0) as u8;
    [r, g, b]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_length_units() {
        let cands = evaluate_input("/u 100km to mi");
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[0].text, "62.137119 mi");

        let cands = evaluate_input("/unit 10in to cm");
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[0].text, "25.4 cm");

        let auto = evaluate_input("/u 1ft");
        assert!(auto.iter().any(|c| c.text == "0.3048 m"));
    }

    #[test]
    fn converts_mass_and_temperature() {
        let mass = evaluate_input("/u 1kg to lb");
        assert_eq!(mass.len(), 1);
        assert_eq!(mass[0].text, "2.204623 lb");

        let oz = evaluate_input("/u 16 oz to g");
        assert_eq!(oz.len(), 1);
        assert_eq!(oz[0].text, "453.59237 g");

        let temp_f = evaluate_input("/u 212F to C");
        assert_eq!(temp_f[0].text, "100°C");

        let temp_k = evaluate_input("/u 0C -> K");
        assert_eq!(temp_k[0].text, "273.15 K");
    }

    #[test]
    fn converts_data_sizes_si_and_iec() {
        let cands = evaluate_input("/u 1GiB to MB");
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[0].text, "1073.7418 MB");

        let gb = evaluate_input("/u 16GiB to GB");
        assert_eq!(gb.len(), 1);
        assert_eq!(gb[0].text, "17.179869 GB");

        let kb = evaluate_input("/u 1KiB to B");
        assert_eq!(kb[0].text, "1024 B");
    }

    #[test]
    fn converts_css_colors_bidirectionally() {
        let from_hex = evaluate_input("/u #ff6600");
        assert_eq!(from_hex[0].text, "rgb(255, 102, 0)");
        assert_eq!(from_hex[1].text, "hsl(24, 100%, 50%)");

        let from_short_hex = evaluate_input("/u #f60 to rgb");
        assert_eq!(from_short_hex[0].text, "rgb(255, 102, 0)");

        let from_rgb = evaluate_input("/u rgb(255, 102, 0)");
        assert_eq!(from_rgb[0].text, "#ff6600");
        assert_eq!(from_rgb[1].text, "hsl(24, 100%, 50%)");

        let from_hsl = evaluate_input("/u hsl(24, 100%, 50%)");
        assert_eq!(from_hsl[0].text, "#ff6600");
        assert_eq!(from_hsl[1].text, "rgb(255, 102, 0)");
    }

    #[test]
    fn clipboard_action_and_prefix_isolation() {
        assert!(evaluate_input("/uuid").is_empty());
        assert!(!evaluate_input("/u").is_empty());

        let res = UnitConverter::clipboard_action(
            "convert".to_string(),
            ClipboardEntry {
                mime_type: "text/plain".to_string(),
                text: Some(" #00ff00 ".to_string()),
                source_app: None,
            },
        );
        assert!(res.success);
        assert_eq!(res.updated_text.as_deref(), Some("rgb(0, 255, 0)"));

        let bad = UnitConverter::clipboard_action(
            "convert".to_string(),
            ClipboardEntry {
                mime_type: "text/plain".to_string(),
                text: Some("hello world".to_string()),
                source_app: None,
            },
        );
        assert!(!bad.success);
    }
}
