//! Rust ports of `packages/docx/src/utils/{drawingmlColor,colorResolver}.ts`.
//! JS semantics are reproduced where they differ from Rust defaults
//! (`parseInt` prefix parsing, UTF-16 `padStart`/`slice`, JS `trim` and
//! case mapping, `NaN` propagation). Prototype-chain lookups such as
//! `HIGHLIGHT_COLORS["toString"]` are not reproduced. Served to TS via the
//! resident facade (pureColor.ts); parity is pinned by `tests/color_font_parity.rs`.

use crate::pure_utils::{js_max, js_min, js_round};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColorValue {
    pub rgb: Option<String>,
    pub theme_color: Option<String>,
    pub theme_tint: Option<String>,
    pub theme_shade: Option<String>,
    pub auto: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThemeColorScheme {
    pub dk1: Option<String>,
    pub lt1: Option<String>,
    pub dk2: Option<String>,
    pub lt2: Option<String>,
    pub accent1: Option<String>,
    pub accent2: Option<String>,
    pub accent3: Option<String>,
    pub accent4: Option<String>,
    pub accent5: Option<String>,
    pub accent6: Option<String>,
    pub hlink: Option<String>,
    pub fol_hlink: Option<String>,
}

impl ThemeColorScheme {
    fn get(&self, slot: &str) -> Option<&str> {
        let value = match slot {
            "dk1" => &self.dk1,
            "lt1" => &self.lt1,
            "dk2" => &self.dk2,
            "lt2" => &self.lt2,
            "accent1" => &self.accent1,
            "accent2" => &self.accent2,
            "accent3" => &self.accent3,
            "accent4" => &self.accent4,
            "accent5" => &self.accent5,
            "accent6" => &self.accent6,
            "hlink" => &self.hlink,
            "folHlink" => &self.fol_hlink,
            _ => return None,
        };
        value.as_deref()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Theme {
    pub color_scheme: Option<ThemeColorScheme>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeMatrixCell {
    pub hex: String,
    pub theme_slot: String,
    pub tint: Option<String>,
    pub shade: Option<String>,
    pub label: String,
}

const SCHEME_KEYS: [&str; 12] = [
    "dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6",
    "hlink", "folHlink",
];

fn default_theme_color(slot: &str) -> Option<&'static str> {
    Some(match slot {
        "dk1" => "000000",
        "lt1" => "FFFFFF",
        "dk2" => "44546A",
        "lt2" => "E7E6E6",
        "accent1" => "4472C4",
        "accent2" => "ED7D31",
        "accent3" => "A5A5A5",
        "accent4" => "FFC000",
        "accent5" => "5B9BD5",
        "accent6" => "70AD47",
        "hlink" => "0563C1",
        "folHlink" => "954F72",
        _ => return None,
    })
}

fn theme_color_alias(name: &str) -> Option<&'static str> {
    Some(match name {
        "dk1" | "dark1" | "text1" | "tx1" => "dk1",
        "lt1" | "light1" | "background1" | "bg1" => "lt1",
        "dk2" | "dark2" | "text2" | "tx2" => "dk2",
        "lt2" | "light2" | "background2" | "bg2" => "lt2",
        "accent1" => "accent1",
        "accent2" => "accent2",
        "accent3" => "accent3",
        "accent4" => "accent4",
        "accent5" => "accent5",
        "accent6" => "accent6",
        "hlink" | "hyperlink" => "hlink",
        "folHlink" | "followedHyperlink" => "folHlink",
        _ => return None,
    })
}

pub(crate) fn is_js_whitespace_char(c: char) -> bool {
    matches!(c,
        '\u{0009}'..='\u{000D}'
        | '\u{0020}'
        | '\u{00A0}'
        | '\u{1680}'
        | '\u{2000}'..='\u{200A}'
        | '\u{2028}'
        | '\u{2029}'
        | '\u{202F}'
        | '\u{205F}'
        | '\u{3000}'
        | '\u{FEFF}')
}

/// JS `parseInt(value, 16)` over UTF-16 code units.
fn js_parse_int_hex(units: &[u16]) -> f64 {
    let mut i = 0;
    while i < units.len() {
        match char::decode_utf16(units[i..].iter().copied()).next() {
            Some(Ok(c)) if is_js_whitespace_char(c) => i += c.len_utf16(),
            _ => break,
        }
    }
    let mut negative = false;
    if i < units.len() && (units[i] == b'+' as u16 || units[i] == b'-' as u16) {
        negative = units[i] == b'-' as u16;
        i += 1;
    }
    if i + 1 < units.len()
        && units[i] == b'0' as u16
        && (units[i + 1] == b'x' as u16 || units[i + 1] == b'X' as u16)
    {
        i += 2;
    }
    let mut value = 0.0_f64;
    let mut digits = 0;
    while i < units.len() {
        let Some(digit) = char::from_u32(u32::from(units[i])).and_then(|c| c.to_digit(16)) else {
            break;
        };
        value = value * 16.0 + f64::from(digit);
        digits += 1;
        i += 1;
    }
    if digits == 0 {
        f64::NAN
    } else if negative {
        -value
    } else {
        value
    }
}

fn parse_modifier_value(hex_value: Option<&str>) -> f64 {
    let Some(hex_value) = hex_value.filter(|v| !v.is_empty()) else {
        return 1.0;
    };
    let units: Vec<u16> = hex_value.encode_utf16().collect();
    let parsed = js_parse_int_hex(&units);
    if parsed.is_nan() { 1.0 } else { parsed / 255.0 }
}

/// `hexToRgb`: components may be negative or exceed 255 for signed or
/// overlong input, exactly as the TS original returns them.
pub fn hex_to_rgb(hex: &str) -> (f64, f64, f64) {
    let mut units: Vec<u16> = hex.encode_utf16().collect();
    if units.len() < 6 {
        let mut padded = vec![b'0' as u16; 6 - units.len()];
        padded.append(&mut units);
        units = padded;
    }
    units.truncate(6);
    let component = |pair: &[u16]| {
        let value = js_parse_int_hex(pair);
        if value.is_nan() { 0.0 } else { value }
    };
    (
        component(&units[0..2]),
        component(&units[2..4]),
        component(&units[4..6]),
    )
}

pub fn rgb_to_hex(r: f64, g: f64, b: f64) -> String {
    let to_hex = |n: f64| {
        let clamped = js_max(0.0, js_min(255.0, js_round(n)));
        if clamped.is_nan() {
            "NaN".to_owned()
        } else {
            format!("{:02x}", clamped as i64)
        }
    };
    format!("{}{}{}", to_hex(r), to_hex(g), to_hex(b)).to_uppercase()
}

pub fn apply_tint(hex: &str, tint: f64) -> String {
    if tint >= 1.0 {
        return hex.to_owned();
    }
    if tint <= 0.0 {
        return "FFFFFF".to_owned();
    }
    let (r, g, b) = hex_to_rgb(hex);
    let channel = |c: f64| {
        js_min(
            255.0,
            js_max(0.0, js_round(c * tint + 255.0 * (1.0 - tint))),
        )
    };
    rgb_to_hex(channel(r), channel(g), channel(b))
}

pub fn apply_shade(hex: &str, shade: f64) -> String {
    if shade >= 1.0 {
        return hex.to_owned();
    }
    if shade <= 0.0 {
        return "000000".to_owned();
    }
    let (r, g, b) = hex_to_rgb(hex);
    let channel = |c: f64| js_min(255.0, js_max(0.0, js_round(c * shade)));
    rgb_to_hex(channel(r), channel(g), channel(b))
}

pub fn get_theme_color_value(theme: Option<&Theme>, slot: &str) -> String {
    let scheme_key = theme_color_alias(slot).unwrap_or(slot);
    if !SCHEME_KEYS.contains(&scheme_key) {
        return "000000".to_owned();
    }
    if let Some(scheme) = theme.and_then(|t| t.color_scheme.as_ref())
        && let Some(value) = scheme.get(scheme_key)
    {
        return value.to_owned();
    }
    default_theme_color(scheme_key)
        .unwrap_or("000000")
        .to_owned()
}

pub fn resolve_theme_color_slot(color_name: &str) -> Option<&'static str> {
    if color_name.is_empty() {
        return None;
    }
    theme_color_alias(color_name).or_else(|| theme_color_alias(&color_name.to_lowercase()))
}

/// `resolveColor` with the TS default `defaultColor` of `"000000"`.
pub fn resolve_color(color: Option<&ColorValue>, theme: Option<&Theme>) -> String {
    resolve_color_with_default(color, theme, "000000")
}

pub fn resolve_color_with_default(
    color: Option<&ColorValue>,
    theme: Option<&Theme>,
    default_color: &str,
) -> String {
    let Some(color) = color.filter(|c| !c.auto) else {
        return format!("#{default_color}");
    };
    let hex_color =
        if let Some(theme_color) = color.theme_color.as_deref().filter(|v| !v.is_empty()) {
            let mut hex = match resolve_theme_color_slot(theme_color) {
                Some(slot) => get_theme_color_value(theme, slot),
                None => color
                    .rgb
                    .clone()
                    .unwrap_or_else(|| default_color.to_owned()),
            };
            if let Some(tint) = color.theme_tint.as_deref().filter(|v| !v.is_empty()) {
                hex = apply_tint(&hex, parse_modifier_value(Some(tint)));
            } else if let Some(shade) = color.theme_shade.as_deref().filter(|v| !v.is_empty()) {
                hex = apply_shade(&hex, parse_modifier_value(Some(shade)));
            }
            hex
        } else if let Some(rgb) = color.rgb.as_deref().filter(|v| !v.is_empty()) {
            if rgb == "auto" {
                default_color.to_owned()
            } else {
                rgb.to_owned()
            }
        } else {
            default_color.to_owned()
        };
    let upper = hex_color.to_uppercase();
    format!("#{}", upper.strip_prefix('#').unwrap_or(&upper))
}

pub fn resolve_color_to_hex(color: Option<&ColorValue>, theme: Option<&Theme>) -> Option<String> {
    let color = color.filter(|c| !c.auto)?;
    if color.theme_color.as_deref().is_some_and(|v| !v.is_empty()) && theme.is_some() {
        return Some(resolve_color(Some(color), theme)[1..].to_owned());
    }
    if let Some(rgb) = color
        .rgb
        .as_deref()
        .filter(|v| !v.is_empty() && *v != "auto")
    {
        let upper = rgb.to_uppercase();
        return Some(upper.strip_prefix('#').unwrap_or(&upper).to_owned());
    }
    None
}

pub fn get_contrasting_color(background: Option<&ColorValue>, theme: Option<&Theme>) -> String {
    if background.is_none() {
        return "#000000".to_owned();
    }
    let resolved = resolve_color(background, theme);
    let (r, g, b) = hex_to_rgb(resolved.strip_prefix('#').unwrap_or(&resolved));
    let luminance = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
    if luminance > 0.5 {
        "#000000".to_owned()
    } else {
        "#FFFFFF".to_owned()
    }
}

pub fn darken_color(color: Option<&ColorValue>, theme: Option<&Theme>, percent: f64) -> String {
    let resolved = resolve_color(color, theme);
    let hex = resolved.strip_prefix('#').unwrap_or(&resolved);
    format!("#{}", apply_shade(hex, 1.0 - percent / 100.0))
}

pub fn lighten_color(color: Option<&ColorValue>, theme: Option<&Theme>, percent: f64) -> String {
    let resolved = resolve_color(color, theme);
    let hex = resolved.strip_prefix('#').unwrap_or(&resolved);
    format!("#{}", apply_tint(hex, 1.0 - percent / 100.0))
}

pub fn blend_colors(
    color1: Option<&ColorValue>,
    color2: Option<&ColorValue>,
    ratio: f64,
    theme: Option<&Theme>,
) -> String {
    let resolved1 = resolve_color(color1, theme);
    let resolved2 = resolve_color(color2, theme);
    let (r1, g1, b1) = hex_to_rgb(resolved1.strip_prefix('#').unwrap_or(&resolved1));
    let (r2, g2, b2) = hex_to_rgb(resolved2.strip_prefix('#').unwrap_or(&resolved2));
    let blend = |a: f64, b: f64| js_round(a * (1.0 - ratio) + b * ratio);
    format!(
        "#{}",
        rgb_to_hex(blend(r1, r2), blend(g1, g2), blend(b1, b2))
    )
}

pub fn get_theme_tint_shade_hex(base_hex: &str, kind: &str, fraction: f64) -> String {
    if kind == "tint" {
        apply_tint(base_hex, 1.0 - fraction)
    } else {
        apply_shade(base_hex, fraction)
    }
}

pub fn generate_theme_tint_shade_matrix(
    color_scheme: Option<&ThemeColorScheme>,
) -> Vec<Vec<ThemeMatrixCell>> {
    const COLUMNS: [(&str, &str); 10] = [
        ("lt1", "Background 1"),
        ("dk1", "Text 1"),
        ("lt2", "Background 2"),
        ("dk2", "Text 2"),
        ("accent1", "Accent 1"),
        ("accent2", "Accent 2"),
        ("accent3", "Accent 3"),
        ("accent4", "Accent 4"),
        ("accent5", "Accent 5"),
        ("accent6", "Accent 6"),
    ];
    const ROWS: [(&str, f64, &str, &str); 6] = [
        ("base", 0.0, "", ""),
        ("tint", 0.8, "CC", ", Lighter 80%"),
        ("tint", 0.6, "99", ", Lighter 60%"),
        ("tint", 0.4, "66", ", Lighter 40%"),
        ("shade", 0.75, "BF", ", Darker 25%"),
        ("shade", 0.5, "80", ", Darker 50%"),
    ];
    ROWS.iter()
        .map(|(kind, value, hex_value, suffix)| {
            COLUMNS
                .iter()
                .map(|(slot, name)| {
                    let base_hex = color_scheme
                        .and_then(|scheme| scheme.get(slot))
                        .or_else(|| default_theme_color(slot))
                        .unwrap_or("000000");
                    let hex = match *kind {
                        "base" => base_hex.to_uppercase(),
                        "tint" => apply_tint(base_hex, 1.0 - value),
                        _ => apply_shade(base_hex, *value),
                    };
                    ThemeMatrixCell {
                        hex,
                        theme_slot: (*slot).to_owned(),
                        tint: (*kind == "tint" && !hex_value.is_empty())
                            .then(|| (*hex_value).to_owned()),
                        shade: (*kind == "shade" && !hex_value.is_empty())
                            .then(|| (*hex_value).to_owned()),
                        label: format!("{name}{suffix}"),
                    }
                })
                .collect()
        })
        .collect()
}

fn highlight_hex(name: &str) -> Option<&'static str> {
    Some(match name {
        "black" => "000000",
        "blue" => "0000FF",
        "cyan" => "00FFFF",
        "darkBlue" => "00008B",
        "darkCyan" => "008B8B",
        "darkGray" => "A9A9A9",
        "darkGreen" => "006400",
        "darkMagenta" => "8B008B",
        "darkRed" => "8B0000",
        "darkYellow" => "808000",
        "green" => "00FF00",
        "lightGray" => "D3D3D3",
        "magenta" => "FF00FF",
        "red" => "FF0000",
        "white" => "FFFFFF",
        "yellow" => "FFFF00",
        "none" => "",
        _ => return None,
    })
}

pub fn resolve_highlight_color(highlight: Option<&str>) -> String {
    let Some(highlight) = highlight.filter(|v| !v.is_empty() && *v != "none") else {
        return String::new();
    };
    match highlight_hex(highlight) {
        Some(hex) if !hex.is_empty() => format!("#{hex}"),
        _ => String::new(),
    }
}

pub fn resolve_shading_color(color: Option<&ColorValue>, theme: Option<&Theme>) -> String {
    let Some(color) = color else {
        return String::new();
    };
    if color.auto {
        return "transparent".to_owned();
    }
    resolve_color(Some(color), theme)
}

fn resolved_luminance(color: &ColorValue, theme: Option<&Theme>) -> f64 {
    let resolved = resolve_color(Some(color), theme);
    let hex = resolved
        .strip_prefix('#')
        .unwrap_or(&resolved)
        .to_lowercase();
    let (r, g, b) = hex_to_rgb(&hex);
    (r + g + b) / 3.0
}

pub fn is_black(color: Option<&ColorValue>, theme: Option<&Theme>) -> bool {
    let Some(color) = color else {
        return false;
    };
    if color.auto {
        return true;
    }
    resolved_luminance(color, theme) < 20.0
}

pub fn is_white(color: Option<&ColorValue>, theme: Option<&Theme>) -> bool {
    let Some(color) = color else {
        return false;
    };
    resolved_luminance(color, theme) > 235.0
}

pub(crate) fn js_trim(value: &str) -> &str {
    value.trim_matches(is_js_whitespace_char)
}

pub fn parse_color_string(color_string: Option<&str>) -> Option<ColorValue> {
    let color_string = color_string.filter(|v| !v.is_empty())?;
    let normalized = js_trim(color_string);
    if normalized.to_lowercase() == "auto" {
        return Some(ColorValue {
            auto: true,
            ..Default::default()
        });
    }
    if let Some(slot) = resolve_theme_color_slot(normalized) {
        return Some(ColorValue {
            theme_color: Some(slot.to_owned()),
            ..Default::default()
        });
    }
    let stripped = normalized.strip_prefix('#').unwrap_or(normalized);
    let hex = stripped.to_uppercase();
    let is_hex = |s: &str, len: usize| s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit());
    if is_hex(&hex, 6) {
        return Some(ColorValue {
            rgb: Some(hex),
            ..Default::default()
        });
    }
    if is_hex(&hex, 3) {
        let expanded: String = hex.chars().flat_map(|c| [c, c]).collect();
        return Some(ColorValue {
            rgb: Some(expanded),
            ..Default::default()
        });
    }
    let mut units: Vec<u16> = hex.encode_utf16().collect();
    if units.len() < 6 {
        let mut padded = vec![b'0' as u16; 6 - units.len()];
        padded.append(&mut units);
        units = padded;
    }
    units.truncate(6);
    Some(ColorValue {
        rgb: Some(String::from_utf16_lossy(&units)),
        ..Default::default()
    })
}

pub fn create_theme_color(theme_color: &str, tint: Option<f64>, shade: Option<f64>) -> ColorValue {
    let modifier = |value: Option<f64>| {
        value
            .filter(|v| *v > 0.0 && *v < 1.0)
            .map(|v| format!("{:02X}", js_round(v * 255.0) as i64))
    };
    ColorValue {
        theme_color: Some(theme_color.to_owned()),
        theme_tint: modifier(tint),
        theme_shade: modifier(shade),
        ..Default::default()
    }
}

pub fn create_rgb_color(hex: &str) -> ColorValue {
    ColorValue {
        rgb: Some(hex.strip_prefix('#').unwrap_or(hex).to_uppercase()),
        ..Default::default()
    }
}

pub fn ensure_hex_prefix(hex: &str) -> String {
    if hex.starts_with('#') {
        hex.to_owned()
    } else {
        format!("#{hex}")
    }
}

pub fn resolve_highlight_to_css(value: &str) -> String {
    let resolved = resolve_highlight_color(Some(value));
    if resolved.is_empty() {
        ensure_hex_prefix(value)
    } else {
        resolved
    }
}

pub fn colors_equal(
    color1: Option<&ColorValue>,
    color2: Option<&ColorValue>,
    theme: Option<&Theme>,
) -> bool {
    match (color1, color2) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            resolve_color(Some(a), theme).to_uppercase()
                == resolve_color(Some(b), theme).to_uppercase()
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Resident facade boundary (stage 2-3 D7 follow-up): JSON marshalling for
// the object-shaped arguments (`ColorValue`, `Theme`, `ThemeColorScheme`)
// so absent vs empty-string fields keep their JS distinction
// (`JSON.stringify` drops `undefined`, keeps `""` and `null`; non-string
// field values are out-of-type and treated as absent). Plain `*_json`
// functions serve the native bindings; `pure_*` wasm wrappers follow the
// D7 naming. Lone surrogates in strings cross as U+FFFD (serde_json),
// unlike the TS originals which preserved them.
// ---------------------------------------------------------------------------

use serde_json::{Map, Value, json};

fn parse_json(value: &str) -> Value {
    serde_json::from_str(value).unwrap_or(Value::Null)
}

fn json_opt_string(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn color_value_from_json(value: &Value) -> Option<ColorValue> {
    if value.is_null() {
        return None;
    }
    Some(ColorValue {
        rgb: json_opt_string(value, "rgb"),
        theme_color: json_opt_string(value, "themeColor"),
        theme_tint: json_opt_string(value, "themeTint"),
        theme_shade: json_opt_string(value, "themeShade"),
        auto: value.get("auto").and_then(Value::as_bool).unwrap_or(false),
    })
}

fn scheme_from_json(value: &Value) -> Option<ThemeColorScheme> {
    if value.is_null() {
        return None;
    }
    Some(ThemeColorScheme {
        dk1: json_opt_string(value, "dk1"),
        lt1: json_opt_string(value, "lt1"),
        dk2: json_opt_string(value, "dk2"),
        lt2: json_opt_string(value, "lt2"),
        accent1: json_opt_string(value, "accent1"),
        accent2: json_opt_string(value, "accent2"),
        accent3: json_opt_string(value, "accent3"),
        accent4: json_opt_string(value, "accent4"),
        accent5: json_opt_string(value, "accent5"),
        accent6: json_opt_string(value, "accent6"),
        hlink: json_opt_string(value, "hlink"),
        fol_hlink: json_opt_string(value, "folHlink"),
    })
}

fn theme_from_json(value: &Value) -> Option<Theme> {
    if value.is_null() {
        return None;
    }
    Some(Theme {
        color_scheme: value.get("colorScheme").and_then(scheme_from_json),
    })
}

fn color_value_to_json(color: &ColorValue) -> String {
    let mut map = Map::new();
    if let Some(rgb) = &color.rgb {
        map.insert("rgb".into(), json!(rgb));
    }
    if let Some(theme_color) = &color.theme_color {
        map.insert("themeColor".into(), json!(theme_color));
    }
    if let Some(tint) = &color.theme_tint {
        map.insert("themeTint".into(), json!(tint));
    }
    if let Some(shade) = &color.theme_shade {
        map.insert("themeShade".into(), json!(shade));
    }
    if color.auto {
        map.insert("auto".into(), json!(true));
    }
    Value::Object(map).to_string()
}

pub fn color_get_theme_value_json(theme_json: &str, slot: &str) -> String {
    let theme = theme_from_json(&parse_json(theme_json));
    get_theme_color_value(theme.as_ref(), slot)
}

pub fn color_resolve_json(color_json: &str, theme_json: &str, default_color: &str) -> String {
    let color = color_value_from_json(&parse_json(color_json));
    let theme = theme_from_json(&parse_json(theme_json));
    resolve_color_with_default(color.as_ref(), theme.as_ref(), default_color)
}

pub fn color_resolve_to_hex_json(color_json: &str, theme_json: &str) -> Option<String> {
    let color = color_value_from_json(&parse_json(color_json));
    let theme = theme_from_json(&parse_json(theme_json));
    resolve_color_to_hex(color.as_ref(), theme.as_ref())
}

pub fn color_contrasting_json(color_json: &str, theme_json: &str) -> String {
    let color = color_value_from_json(&parse_json(color_json));
    let theme = theme_from_json(&parse_json(theme_json));
    get_contrasting_color(color.as_ref(), theme.as_ref())
}

pub fn color_darken_json(color_json: &str, theme_json: &str, percent: f64) -> String {
    let color = color_value_from_json(&parse_json(color_json));
    let theme = theme_from_json(&parse_json(theme_json));
    darken_color(color.as_ref(), theme.as_ref(), percent)
}

pub fn color_lighten_json(color_json: &str, theme_json: &str, percent: f64) -> String {
    let color = color_value_from_json(&parse_json(color_json));
    let theme = theme_from_json(&parse_json(theme_json));
    lighten_color(color.as_ref(), theme.as_ref(), percent)
}

pub fn color_blend_json(
    color1_json: &str,
    color2_json: &str,
    ratio: f64,
    theme_json: &str,
) -> String {
    let color1 = color_value_from_json(&parse_json(color1_json));
    let color2 = color_value_from_json(&parse_json(color2_json));
    let theme = theme_from_json(&parse_json(theme_json));
    blend_colors(color1.as_ref(), color2.as_ref(), ratio, theme.as_ref())
}

pub fn color_matrix_json(scheme_json: &str) -> String {
    let scheme = scheme_from_json(&parse_json(scheme_json));
    let rows: Vec<Vec<Value>> = generate_theme_tint_shade_matrix(scheme.as_ref())
        .iter()
        .map(|row| {
            row.iter()
                .map(|cell| {
                    let mut map = Map::new();
                    map.insert("hex".into(), json!(cell.hex));
                    map.insert("themeSlot".into(), json!(cell.theme_slot));
                    if let Some(tint) = &cell.tint {
                        map.insert("tint".into(), json!(tint));
                    }
                    if let Some(shade) = &cell.shade {
                        map.insert("shade".into(), json!(shade));
                    }
                    map.insert("label".into(), json!(cell.label));
                    Value::Object(map)
                })
                .collect()
        })
        .collect();
    json!(rows).to_string()
}

pub fn color_shading_json(color_json: &str, theme_json: &str) -> String {
    let color = color_value_from_json(&parse_json(color_json));
    let theme = theme_from_json(&parse_json(theme_json));
    resolve_shading_color(color.as_ref(), theme.as_ref())
}

pub fn color_is_black_json(color_json: &str, theme_json: &str) -> bool {
    let color = color_value_from_json(&parse_json(color_json));
    let theme = theme_from_json(&parse_json(theme_json));
    is_black(color.as_ref(), theme.as_ref())
}

pub fn color_is_white_json(color_json: &str, theme_json: &str) -> bool {
    let color = color_value_from_json(&parse_json(color_json));
    let theme = theme_from_json(&parse_json(theme_json));
    is_white(color.as_ref(), theme.as_ref())
}

pub fn color_equal_json(color1_json: &str, color2_json: &str, theme_json: &str) -> bool {
    let color1 = color_value_from_json(&parse_json(color1_json));
    let color2 = color_value_from_json(&parse_json(color2_json));
    let theme = theme_from_json(&parse_json(theme_json));
    colors_equal(color1.as_ref(), color2.as_ref(), theme.as_ref())
}

pub fn color_parse_string_json(color_string: Option<&str>) -> Option<String> {
    parse_color_string(color_string).map(|color| color_value_to_json(&color))
}

pub fn color_create_theme_json(theme_color: &str, tint: Option<f64>, shade: Option<f64>) -> String {
    color_value_to_json(&create_theme_color(theme_color, tint, shade))
}

pub fn color_create_rgb_json(hex: &str) -> String {
    color_value_to_json(&create_rgb_color(hex))
}

#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_hex_to_rgb(hex: &str) -> Vec<f64> {
    let (r, g, b) = hex_to_rgb(hex);
    vec![r, g, b]
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_rgb_to_hex(r: f64, g: f64, b: f64) -> String {
    rgb_to_hex(r, g, b)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_apply_tint(hex: &str, tint: f64) -> String {
    apply_tint(hex, tint)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_apply_shade(hex: &str, shade: f64) -> String {
    apply_shade(hex, shade)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_get_theme_color_value(theme_json: &str, slot: &str) -> String {
    color_get_theme_value_json(theme_json, slot)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_resolve_theme_color_slot(color_name: &str) -> Option<String> {
    resolve_theme_color_slot(color_name).map(str::to_owned)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_resolve_color(color_json: &str, theme_json: &str, default_color: &str) -> String {
    color_resolve_json(color_json, theme_json, default_color)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_resolve_color_to_hex(color_json: &str, theme_json: &str) -> Option<String> {
    color_resolve_to_hex_json(color_json, theme_json)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_get_contrasting_color(color_json: &str, theme_json: &str) -> String {
    color_contrasting_json(color_json, theme_json)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_darken_color(color_json: &str, theme_json: &str, percent: f64) -> String {
    color_darken_json(color_json, theme_json, percent)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_lighten_color(color_json: &str, theme_json: &str, percent: f64) -> String {
    color_lighten_json(color_json, theme_json, percent)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_blend_colors(
    color1_json: &str,
    color2_json: &str,
    ratio: f64,
    theme_json: &str,
) -> String {
    color_blend_json(color1_json, color2_json, ratio, theme_json)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_get_theme_tint_shade_hex(base_hex: &str, kind: &str, fraction: f64) -> String {
    get_theme_tint_shade_hex(base_hex, kind, fraction)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_generate_theme_tint_shade_matrix(scheme_json: &str) -> String {
    color_matrix_json(scheme_json)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_resolve_highlight_color(highlight: Option<String>) -> String {
    resolve_highlight_color(highlight.as_deref())
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_resolve_shading_color(color_json: &str, theme_json: &str) -> String {
    color_shading_json(color_json, theme_json)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_is_black(color_json: &str, theme_json: &str) -> bool {
    color_is_black_json(color_json, theme_json)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_is_white(color_json: &str, theme_json: &str) -> bool {
    color_is_white_json(color_json, theme_json)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_parse_color_string(color_string: Option<String>) -> Option<String> {
    color_parse_string_json(color_string.as_deref())
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_create_theme_color(theme_color: &str, tint: Option<f64>, shade: Option<f64>) -> String {
    color_create_theme_json(theme_color, tint, shade)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_create_rgb_color(hex: &str) -> String {
    color_create_rgb_json(hex)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_ensure_hex_prefix(hex: &str) -> String {
    ensure_hex_prefix(hex)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_resolve_highlight_to_css(value: &str) -> String {
    resolve_highlight_to_css(value)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_colors_equal(color1_json: &str, color2_json: &str, theme_json: &str) -> bool {
    color_equal_json(color1_json, color2_json, theme_json)
}
