//! Parity against the frozen golden JSON, generated from the TS originals before their deletion; do not regenerate from Rust/facade.

use docx_parse::color::*;
use docx_parse::font_family::{FontFamily, merge_font_family};
use serde_json::{Map, Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/color-font-golden.json")).expect("golden json")
}

fn from_bits(hex: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(hex, 16).expect("f64 bits"))
}

fn cases<'a>(value: &'a Value, key: &str) -> &'a Vec<Value> {
    value[key].as_array().expect("array")
}

fn opt_string(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn color_value(value: &Value) -> Option<ColorValue> {
    if value.is_null() {
        return None;
    }
    Some(ColorValue {
        rgb: opt_string(value, "rgb"),
        theme_color: opt_string(value, "themeColor"),
        theme_tint: opt_string(value, "themeTint"),
        theme_shade: opt_string(value, "themeShade"),
        auto: value.get("auto").and_then(Value::as_bool).unwrap_or(false),
    })
}

fn scheme(value: &Value) -> Option<ThemeColorScheme> {
    if value.is_null() {
        return None;
    }
    Some(ThemeColorScheme {
        dk1: opt_string(value, "dk1"),
        lt1: opt_string(value, "lt1"),
        dk2: opt_string(value, "dk2"),
        lt2: opt_string(value, "lt2"),
        accent1: opt_string(value, "accent1"),
        accent2: opt_string(value, "accent2"),
        accent3: opt_string(value, "accent3"),
        accent4: opt_string(value, "accent4"),
        accent5: opt_string(value, "accent5"),
        accent6: opt_string(value, "accent6"),
        hlink: opt_string(value, "hlink"),
        fol_hlink: opt_string(value, "folHlink"),
    })
}

fn theme(value: &Value) -> Option<Theme> {
    if value.is_null() {
        return None;
    }
    Some(Theme {
        color_scheme: value.get("colorScheme").and_then(scheme),
    })
}

fn color_json(color: &ColorValue) -> Value {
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
    Value::Object(map)
}

#[test]
fn color_primitives_match_ts() {
    let golden = golden();
    let mut checked = 0;
    for case in cases(&golden, "hexToRgb") {
        let input = case[0].as_str().unwrap();
        let (r, g, b) = hex_to_rgb(input);
        for (actual, expected) in [r, g, b].iter().zip(case[1].as_array().unwrap()) {
            assert_eq!(
                actual.to_bits(),
                from_bits(expected.as_str().unwrap()).to_bits(),
                "hexToRgb({input:?})"
            );
        }
        checked += 1;
    }
    for case in cases(&golden, "rgbToHex") {
        let args: Vec<f64> = case[0]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| from_bits(v.as_str().unwrap()))
            .collect();
        assert_eq!(
            rgb_to_hex(args[0], args[1], args[2]),
            case[1].as_str().unwrap(),
            "rgbToHex({args:?})"
        );
        checked += 1;
    }
    for (key, f) in [
        ("applyTint", apply_tint as fn(&str, f64) -> String),
        ("applyShade", apply_shade),
    ] {
        for case in cases(&golden, key) {
            let hex = case[0].as_str().unwrap();
            let factor = from_bits(case[1].as_str().unwrap());
            assert_eq!(
                f(hex, factor),
                case[2].as_str().unwrap(),
                "{key}({hex:?}, {factor})"
            );
            checked += 1;
        }
    }
    for case in cases(&golden, "tintShadeHex") {
        let hex = case[0].as_str().unwrap();
        let kind = case[1].as_str().unwrap();
        let fraction = from_bits(case[2].as_str().unwrap());
        assert_eq!(
            get_theme_tint_shade_hex(hex, kind, fraction),
            case[3].as_str().unwrap(),
            "getThemeTintShadeHex({hex:?}, {kind}, {fraction})"
        );
        checked += 1;
    }
    for case in cases(&golden, "slot") {
        let input = case[0].as_str().unwrap();
        assert_eq!(
            resolve_theme_color_slot(input),
            case[1].as_str(),
            "resolveThemeColorSlot({input:?})"
        );
        checked += 1;
    }
    for case in cases(&golden, "themeValue") {
        let theme = theme(&case[0]);
        let slot = case[1].as_str().unwrap();
        assert_eq!(
            get_theme_color_value(theme.as_ref(), slot),
            case[2].as_str().unwrap(),
            "getThemeColorValue({slot:?})"
        );
        checked += 1;
    }
    assert!(checked > 9_000, "checked {checked}");
}

#[test]
fn color_resolution_matches_ts() {
    let golden = golden();
    let mut checked = 0;
    for case in cases(&golden, "resolveCases") {
        let color = color_value(&case[0]);
        let theme = theme(&case[1]);
        let ctx = format!("color={} theme={}", case[0], case[1]);
        assert_eq!(
            resolve_color(color.as_ref(), theme.as_ref()),
            case[2].as_str().unwrap(),
            "resolveColor {ctx}"
        );
        assert_eq!(
            resolve_color_to_hex(color.as_ref(), theme.as_ref()).as_deref(),
            case[3].as_str(),
            "resolveColorToHex {ctx}"
        );
        assert_eq!(
            resolve_shading_color(color.as_ref(), theme.as_ref()),
            case[4].as_str().unwrap(),
            "resolveShadingColor {ctx}"
        );
        assert_eq!(
            is_black(color.as_ref(), theme.as_ref()),
            case[5].as_bool().unwrap(),
            "isBlack {ctx}"
        );
        assert_eq!(
            is_white(color.as_ref(), theme.as_ref()),
            case[6].as_bool().unwrap(),
            "isWhite {ctx}"
        );
        assert_eq!(
            get_contrasting_color(color.as_ref(), theme.as_ref()),
            case[7].as_str().unwrap(),
            "getContrastingColor {ctx}"
        );
        checked += 1;
    }
    let custom_theme = theme(&json!({"colorScheme": {
        "dk1": "010203", "lt1": "FEFEFE", "dk2": "101010", "lt2": "202020",
        "accent1": "FF0000", "accent2": "00FF00", "accent3": "0000FF",
        "accent4": "FFFF00", "accent5": "FF00FF", "accent6": "00FFFF",
        "hlink": "123456", "folHlink": "654321"
    }}));
    for case in cases(&golden, "darkenLighten") {
        let color = color_value(&case[0]);
        let percent = from_bits(case[1].as_str().unwrap());
        assert_eq!(
            darken_color(color.as_ref(), custom_theme.as_ref(), percent),
            case[2].as_str().unwrap(),
            "darkenColor({}, {percent})",
            case[0]
        );
        assert_eq!(
            lighten_color(color.as_ref(), custom_theme.as_ref(), percent),
            case[3].as_str().unwrap(),
            "lightenColor({}, {percent})",
            case[0]
        );
        checked += 1;
    }
    for case in cases(&golden, "blend") {
        let color1 = color_value(&case[0]);
        let color2 = color_value(&case[1]);
        let ratio = from_bits(case[2].as_str().unwrap());
        assert_eq!(
            blend_colors(
                color1.as_ref(),
                color2.as_ref(),
                ratio,
                custom_theme.as_ref()
            ),
            case[3].as_str().unwrap(),
            "blendColors({}, {}, {ratio})",
            case[0],
            case[1]
        );
        checked += 1;
    }
    for case in cases(&golden, "colorsEqual") {
        let color1 = color_value(&case[0]);
        let color2 = color_value(&case[1]);
        let theme = theme(&case[2]);
        assert_eq!(
            colors_equal(color1.as_ref(), color2.as_ref(), theme.as_ref()),
            case[3].as_bool().unwrap(),
            "colorsEqual({}, {})",
            case[0],
            case[1]
        );
        checked += 1;
    }
    assert!(checked > 900, "checked {checked}");
}

#[test]
fn color_construction_matches_ts() {
    let golden = golden();
    let mut checked = 0;
    for case in cases(&golden, "highlight") {
        assert_eq!(
            resolve_highlight_color(case[0].as_str()),
            case[1].as_str().unwrap(),
            "resolveHighlightColor({})",
            case[0]
        );
        checked += 1;
    }
    for case in cases(&golden, "highlightToCss") {
        let input = case[0].as_str().unwrap();
        assert_eq!(
            resolve_highlight_to_css(input),
            case[1].as_str().unwrap(),
            "resolveHighlightToCss({input:?})"
        );
        checked += 1;
    }
    for case in cases(&golden, "ensureHex") {
        let input = case[0].as_str().unwrap();
        assert_eq!(
            ensure_hex_prefix(input),
            case[1].as_str().unwrap(),
            "ensureHexPrefix({input:?})"
        );
        checked += 1;
    }
    for case in cases(&golden, "parseColor") {
        let actual = parse_color_string(case[0].as_str()).map(|c| color_json(&c));
        assert_eq!(
            actual.as_ref().unwrap_or(&Value::Null),
            &case[1],
            "parseColorString({})",
            case[0]
        );
        checked += 1;
    }
    for case in cases(&golden, "createTheme") {
        let tint = case[1].as_str().map(from_bits);
        let shade = case[2].as_str().map(from_bits);
        let actual = create_theme_color(case[0].as_str().unwrap(), tint, shade);
        assert_eq!(
            color_json(&actual),
            case[3],
            "createThemeColor({}, {tint:?}, {shade:?})",
            case[0]
        );
        checked += 1;
    }
    for case in cases(&golden, "createRgb") {
        let input = case[0].as_str().unwrap();
        assert_eq!(
            color_json(&create_rgb_color(input)),
            case[1],
            "createRgbColor({input:?})"
        );
        checked += 1;
    }
    for case in cases(&golden, "matrix") {
        let scheme = scheme(&case[0]);
        let actual: Vec<Vec<Value>> = generate_theme_tint_shade_matrix(scheme.as_ref())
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
        assert_eq!(json!(actual), case[1], "generateThemeTintShadeMatrix");
        checked += 1;
    }
    assert!(checked > 150, "checked {checked}");
}

fn font_family(value: &Value) -> Option<FontFamily> {
    if value.is_null() {
        return None;
    }
    const KNOWN: [&str; 9] = [
        "ascii",
        "hAnsi",
        "eastAsia",
        "cs",
        "asciiTheme",
        "hAnsiTheme",
        "eastAsiaTheme",
        "csTheme",
        "hint",
    ];
    let extra = value
        .as_object()
        .map(|map| {
            map.iter()
                .filter(|(key, _)| !KNOWN.contains(&key.as_str()))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        })
        .unwrap_or_default();
    Some(FontFamily {
        ascii: opt_string(value, "ascii"),
        h_ansi: opt_string(value, "hAnsi"),
        east_asia: opt_string(value, "eastAsia"),
        cs: opt_string(value, "cs"),
        ascii_theme: opt_string(value, "asciiTheme"),
        h_ansi_theme: opt_string(value, "hAnsiTheme"),
        east_asia_theme: opt_string(value, "eastAsiaTheme"),
        cs_theme: opt_string(value, "csTheme"),
        hint: opt_string(value, "hint"),
        extra,
    })
}

fn font_family_json(font: &FontFamily) -> Value {
    let mut map = Map::new();
    for (key, value) in [
        ("ascii", &font.ascii),
        ("hAnsi", &font.h_ansi),
        ("eastAsia", &font.east_asia),
        ("cs", &font.cs),
        ("asciiTheme", &font.ascii_theme),
        ("hAnsiTheme", &font.h_ansi_theme),
        ("eastAsiaTheme", &font.east_asia_theme),
        ("csTheme", &font.cs_theme),
        ("hint", &font.hint),
    ] {
        if let Some(value) = value {
            map.insert(key.into(), json!(value));
        }
    }
    for (key, value) in &font.extra {
        map.insert(key.clone(), value.clone());
    }
    Value::Object(map)
}

#[test]
fn font_family_merge_matches_ts() {
    let golden = golden();
    let mut checked = 0;
    for case in cases(&golden, "mergeFont") {
        let target = font_family(&case[0]);
        let source = font_family(&case[1]).expect("source");
        let actual = merge_font_family(target.as_ref(), &source);
        assert_eq!(
            font_family_json(&actual),
            case[2],
            "mergeFontFamily({}, {})",
            case[0],
            case[1]
        );
        checked += 1;
    }
    assert_eq!(checked, 110);
}
