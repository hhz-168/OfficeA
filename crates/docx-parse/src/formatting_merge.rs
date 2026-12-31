//! Rust ports of `packages/docx/src/utils/{text,paragraph}FormattingMerge.ts`.
//!
//! The TS originals merge open records (`Object.keys` iteration, shallow
//! merge of object-shaped fields, primitive replace), so the port works
//! on `serde_json::Map` and reproduces JS spread / `Object.keys` /
//! truthiness semantics for the shapes that can occur. An absent key
//! models `undefined` (skipped as a source value); a present `null` is
//! a real value, as in JS. Key order is not preserved (`serde_json::Map`
//! without `preserve_order`), matching the batch-2 `font_family` caveat.
//! Served to TS via the resident facade (`pureFormattingMerge.ts`);
//! parity is pinned by `tests/table_list_formatting_parity.rs`.

use serde_json::{Map, Value};

/// JS truthiness for JSON-representable values.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// Entries JS object spread (`{...value}`) copies: own enumerable keys
/// of objects, index keys of arrays and strings (by code point; astral
/// characters diverge from JS UTF-16 index keys), nothing for other
/// primitives or `null`.
fn spread_entries(value: &Value) -> Vec<(String, Value)> {
    match value {
        Value::Object(map) => map.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v.clone()))
            .collect(),
        Value::String(s) => s
            .chars()
            .enumerate()
            .map(|(i, c)| (i.to_string(), Value::String(c.to_string())))
            .collect(),
        _ => Vec::new(),
    }
}

fn spread_into(result: &mut Map<String, Value>, value: &Value) {
    for (key, entry) in spread_entries(value) {
        result.insert(key, entry);
    }
}

/// `Object.keys(value)` paired with each value, for the source side of
/// a merge. Same key rules as [`spread_entries`].
fn own_entries(value: &Value) -> Vec<(String, Value)> {
    spread_entries(value)
}

fn is_object_like(value: &Value) -> bool {
    matches!(value, Value::Object(_) | Value::Array(_))
}

/// Value-level `mergeFontFamily` (ECMA-376 §17.3.2.27 pair replace),
/// kept generic over JSON values so non-string slot values and extra
/// keys travel exactly as in TS. The typed API is
/// [`crate::font_family::merge_font_family`].
fn merge_font_family_value(target: Option<&Value>, source: &Value) -> Value {
    let mut result = Map::new();
    if let Some(target) = target {
        spread_into(&mut result, target);
    }
    let src = own_entries(source);
    let get = |key: &str| src.iter().find(|(k, _)| k == key).map(|(_, v)| v);
    const PAIRS: [(&str, &str); 4] = [
        ("ascii", "asciiTheme"),
        ("hAnsi", "hAnsiTheme"),
        ("eastAsia", "eastAsiaTheme"),
        ("cs", "csTheme"),
    ];
    for (explicit, theme) in PAIRS {
        if get(explicit).is_some() || get(theme).is_some() {
            result.remove(explicit);
            result.remove(theme);
            if let Some(value) = get(explicit) {
                result.insert(explicit.to_owned(), value.clone());
            }
            if let Some(value) = get(theme) {
                result.insert(theme.to_owned(), value.clone());
            }
        }
    }
    for (key, value) in &src {
        if !PAIRS.iter().any(|(e, t)| key == e || key == t) {
            result.insert(key.clone(), value.clone());
        }
    }
    Value::Object(result)
}

/// Field access for the `color` rule: `c.rgb` etc. on an object-like
/// value; arrays have no such fields in JSON form.
fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_object().and_then(|map| map.get(key))
}

fn merge_text_value(target: Option<&Value>, source: Option<&Value>) -> Option<Value> {
    // Falsy sides short-circuit in JS: `if (!source) return target`
    // (after the both-falsy `undefined` case), `if (!target) return
    // {...source}`.
    let source = match source {
        Some(source) if truthy(source) => source,
        _ => {
            return match (target, source) {
                (None, _) => None,
                (Some(target), None) => Some(target.clone()),
                (Some(target), Some(_)) if truthy(target) => Some(target.clone()),
                (Some(_), Some(_)) => None,
            };
        }
    };
    let target = match target {
        Some(target) if truthy(target) => target,
        _ => {
            let mut result = Map::new();
            spread_into(&mut result, source);
            return Some(Value::Object(result));
        }
    };

    let mut result = Map::new();
    spread_into(&mut result, target);

    for (key, value) in own_entries(source) {
        if key == "fontFamily" && is_object_like(&value) {
            let merged = merge_font_family_value(field(target, "fontFamily"), &value);
            result.insert(key, merged);
            continue;
        }
        if key == "color" && is_object_like(&value) {
            let has_explicit = ["rgb", "themeColor", "themeTint", "themeShade"]
                .iter()
                .any(|name| field(&value, name).is_some_and(truthy));
            let auto = field(&value, "auto").is_some_and(truthy);
            if !auto || has_explicit {
                result.insert(key, value);
            }
            continue;
        }
        if matches!(value, Value::Object(_)) {
            let mut merged = Map::new();
            if let Some(base) = field(target, &key) {
                if !base.is_null() {
                    spread_into(&mut merged, base);
                }
            }
            spread_into(&mut merged, &value);
            result.insert(key, Value::Object(merged));
            continue;
        }
        result.insert(key, value);
    }

    Some(Value::Object(result))
}

/// Merge two `TextFormatting` records (source overrides target) per
/// ECMA-376 §17.3.2: `fontFamily` merges per slot pair, `color` with
/// `auto` and no explicit color/theme does not override, other
/// object-shaped fields shallow-merge, primitives and arrays replace.
/// `None` models `undefined`/`null` on either side.
pub fn merge_text_formatting(
    target: Option<&Map<String, Value>>,
    source: Option<&Map<String, Value>>,
) -> Option<Map<String, Value>> {
    let target_value = target.map(|map| Value::Object(map.clone()));
    let source_value = source.map(|map| Value::Object(map.clone()));
    match merge_text_value(target_value.as_ref(), source_value.as_ref()) {
        Some(Value::Object(map)) => Some(map),
        _ => None,
    }
}

const TOGGLE_KEYS: [&str; 13] = [
    "bold",
    "boldCs",
    "italic",
    "italicCs",
    "allCaps",
    "smallCaps",
    "strike",
    "doubleStrike",
    "outline",
    "shadow",
    "emboss",
    "imprint",
    "hidden",
];

/// `mergeStyleRunFormatting`: text merge, then boolean toggle fields
/// present in `source` become `!!target[key] !== source[key]` (style
/// on/off properties toggle against the inherited value).
pub fn merge_style_run_formatting(
    target: Option<&Map<String, Value>>,
    source: Option<&Map<String, Value>>,
) -> Option<Map<String, Value>> {
    let mut result = merge_text_formatting(target, source)?;
    let Some(source) = source else {
        return Some(result);
    };
    for key in TOGGLE_KEYS {
        if let Some(Value::Bool(source_value)) = source.get(key) {
            let target_truthy = target.and_then(|map| map.get(key)).is_some_and(truthy);
            result.insert(key.to_owned(), Value::Bool(target_truthy != *source_value));
        }
    }
    Some(result)
}

/// Merge two `ParagraphFormatting` records: `runProperties` merges via
/// [`merge_text_formatting`], `borders`/`numPr`/`frame` shallow-merge,
/// `tabs` arrays are copied, everything else replaces.
pub fn merge_paragraph_formatting(
    target: Option<&Map<String, Value>>,
    source: Option<&Map<String, Value>>,
) -> Option<Map<String, Value>> {
    let source = match source {
        None => return target.cloned(),
        Some(source) => source,
    };
    let target = match target {
        None => return Some(source.clone()),
        Some(target) => target,
    };

    let mut result = target.clone();
    for (key, value) in source {
        match key.as_str() {
            "runProperties" => {
                let base = result.get("runProperties").cloned();
                match merge_text_value(base.as_ref(), Some(value)) {
                    Some(merged) => {
                        result.insert(key.clone(), merged);
                    }
                    None => {
                        result.remove(key);
                    }
                }
            }
            "borders" | "numPr" | "frame" => {
                let mut merged = Map::new();
                if let Some(base) = result.get(key) {
                    if truthy(base) {
                        spread_into(&mut merged, base);
                    }
                }
                if truthy(value) {
                    spread_into(&mut merged, value);
                }
                result.insert(key.clone(), Value::Object(merged));
            }
            "tabs" if value.is_array() => {
                result.insert(key.clone(), value.clone());
            }
            _ => {
                result.insert(key.clone(), value.clone());
            }
        }
    }
    Some(result)
}

// ---------------------------------------------------------------------------
// Resident facade boundary (stage 2-3 D7 follow-up): JSON marshalling for
// the open-record arguments so absent vs `null` fields keep their JS
// distinction (`JSON.stringify` drops `undefined`, keeps `null`).
// Non-object top-level arguments are out of type and treated as absent.
// Plain `*_json` functions serve the native bindings; `pure_*` wasm
// wrappers follow the D7 naming. Divergences at this boundary: result
// key order is sorted (no `preserve_order`), lone surrogates cross as
// U+FFFD, `NaN`/`Infinity` field values cross as `null` and `-0` as
// `0`, and spreading a string field value indexes by code point where
// JS indexes UTF-16 units (astral characters diverge).
// ---------------------------------------------------------------------------

fn record_from_json(value: &str) -> Option<Map<String, Value>> {
    serde_json::from_str::<Value>(value)
        .ok()
        .and_then(|value| value.as_object().cloned())
}

fn record_to_json(record: Option<Map<String, Value>>) -> Option<String> {
    record.map(|map| Value::Object(map).to_string())
}

pub fn formatting_merge_text_json(target_json: &str, source_json: &str) -> Option<String> {
    let target = record_from_json(target_json);
    let source = record_from_json(source_json);
    record_to_json(merge_text_formatting(target.as_ref(), source.as_ref()))
}

pub fn formatting_merge_style_run_json(target_json: &str, source_json: &str) -> Option<String> {
    let target = record_from_json(target_json);
    let source = record_from_json(source_json);
    record_to_json(merge_style_run_formatting(target.as_ref(), source.as_ref()))
}

pub fn formatting_merge_paragraph_json(target_json: &str, source_json: &str) -> Option<String> {
    let target = record_from_json(target_json);
    let source = record_from_json(source_json);
    record_to_json(merge_paragraph_formatting(target.as_ref(), source.as_ref()))
}

#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_merge_text_formatting(target_json: &str, source_json: &str) -> Option<String> {
    formatting_merge_text_json(target_json, source_json)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_merge_style_run_formatting(target_json: &str, source_json: &str) -> Option<String> {
    formatting_merge_style_run_json(target_json, source_json)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_merge_paragraph_formatting(target_json: &str, source_json: &str) -> Option<String> {
    formatting_merge_paragraph_json(target_json, source_json)
}
