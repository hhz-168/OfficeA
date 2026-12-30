//! Rust port of `packages/docx/src/utils/fontFamilyMerge.ts`.
//! `None` fields model absent/`undefined` TS properties; non-paired keys
//! other than `hint` travel in `extra`. Served to TS via the resident facade (pureFontFamily.ts); parity is pinned
//! by `tests/color_font_parity.rs`.

use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FontFamily {
    pub ascii: Option<String>,
    pub h_ansi: Option<String>,
    pub east_asia: Option<String>,
    pub cs: Option<String>,
    pub ascii_theme: Option<String>,
    pub h_ansi_theme: Option<String>,
    pub east_asia_theme: Option<String>,
    pub cs_theme: Option<String>,
    pub hint: Option<String>,
    pub extra: Vec<(String, Value)>,
}

/// Merge two `<w:rFonts>` references per ECMA-376 §17.3.2.27: when the
/// source touches either side of an explicit/theme pair, both sides are
/// replaced from the source so a stale theme reference cannot leak
/// through and override an explicit name.
pub fn merge_font_family(target: Option<&FontFamily>, source: &FontFamily) -> FontFamily {
    let mut result = target.cloned().unwrap_or_default();
    let pairs: [(
        fn(&FontFamily) -> &Option<String>,
        fn(&mut FontFamily) -> &mut Option<String>,
        fn(&FontFamily) -> &Option<String>,
        fn(&mut FontFamily) -> &mut Option<String>,
    ); 4] = [
        (
            |f| &f.ascii,
            |f| &mut f.ascii,
            |f| &f.ascii_theme,
            |f| &mut f.ascii_theme,
        ),
        (
            |f| &f.h_ansi,
            |f| &mut f.h_ansi,
            |f| &f.h_ansi_theme,
            |f| &mut f.h_ansi_theme,
        ),
        (
            |f| &f.east_asia,
            |f| &mut f.east_asia,
            |f| &f.east_asia_theme,
            |f| &mut f.east_asia_theme,
        ),
        (
            |f| &f.cs,
            |f| &mut f.cs,
            |f| &f.cs_theme,
            |f| &mut f.cs_theme,
        ),
    ];
    for (explicit, explicit_mut, theme, theme_mut) in pairs {
        if explicit(source).is_some() || theme(source).is_some() {
            *explicit_mut(&mut result) = explicit(source).clone();
            *theme_mut(&mut result) = theme(source).clone();
        }
    }
    if source.hint.is_some() {
        result.hint = source.hint.clone();
    }
    for (key, value) in &source.extra {
        if let Some(existing) = result.extra.iter_mut().find(|(k, _)| k == key) {
            existing.1 = value.clone();
        } else {
            result.extra.push((key.clone(), value.clone()));
        }
    }
    result
}

// ---------------------------------------------------------------------------
// Resident facade boundary (stage 2-3 D7 follow-up): JSON marshalling.
// `undefined` fields are dropped by `JSON.stringify` and stay absent;
// non-paired keys travel in `extra` with their JSON values intact. Known
// keys with `null`/non-string values are out-of-type and treated as
// absent (the TS original would have carried `null` through the pair
// replacement). Key order of the result is not preserved.
// ---------------------------------------------------------------------------

use serde_json::{Map, json};

const KNOWN_KEYS: [&str; 9] = [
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

fn font_family_from_json(value: &Value) -> Option<FontFamily> {
    if value.is_null() {
        return None;
    }
    let opt = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    let extra = value
        .as_object()
        .map(|map| {
            map.iter()
                .filter(|(key, _)| !KNOWN_KEYS.contains(&key.as_str()))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        })
        .unwrap_or_default();
    Some(FontFamily {
        ascii: opt("ascii"),
        h_ansi: opt("hAnsi"),
        east_asia: opt("eastAsia"),
        cs: opt("cs"),
        ascii_theme: opt("asciiTheme"),
        h_ansi_theme: opt("hAnsiTheme"),
        east_asia_theme: opt("eastAsiaTheme"),
        cs_theme: opt("csTheme"),
        hint: opt("hint"),
        extra,
    })
}

fn font_family_to_json(font: &FontFamily) -> String {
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
    Value::Object(map).to_string()
}

pub fn font_merge_json(target_json: &str, source_json: &str) -> String {
    let target: Value = serde_json::from_str(target_json).unwrap_or(Value::Null);
    let source: Value = serde_json::from_str(source_json).unwrap_or(Value::Null);
    let target = font_family_from_json(&target);
    let source = font_family_from_json(&source).unwrap_or_default();
    font_family_to_json(&merge_font_family(target.as_ref(), &source))
}

#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_merge_font_family(target_json: &str, source_json: &str) -> String {
    font_merge_json(target_json, source_json)
}
