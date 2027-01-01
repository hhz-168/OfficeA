//! Port of `packages/docx/src/utils/documentPickerFonts.ts` and
//! `fontOptions.ts`.
//!
//! Two boundaries stay with the caller, by design:
//! - `getRenderableDocumentFonts` is not ported: it walks a parsed
//!   document via `fontExtractor.ts` (not yet ported) and defaults to
//!   `canRenderFont` from `fontLoader.ts`, a DOM/canvas probe.
//!   `select_renderable_fonts` is the pure core with both the probe and
//!   the `resolveFontFamily(...).cssFallback` lookup (from the not yet
//!   ported `fontResolver.ts`) injected, mirroring the TS `canRender`
//!   injection point.
//! - `normalizeFontFamilies` reads `process.env.NODE_ENV` and emits
//!   `console.warn` in dev. Rust has neither; the caller passes `is_dev`
//!   and receives the exact warning strings to log. That is the one
//!   deliberate divergence in this module: the side effect becomes data.
//!
//! The D7 facade wrappers at the bottom keep object identity on the JS
//! side: `exclude_fonts_by_name_json` returns kept indices and
//! `normalize_font_families_json` an expand/keep plan, so font objects
//! never cross JSON. `select_renderable_fonts_json` replays the
//! selection with the probe results gathered so far and returns the
//! next name to probe, preserving the TS probe order and count.

use std::collections::HashSet;

use serde_json::{Value, json};

use crate::color::js_trim;

#[derive(Debug, Clone, PartialEq)]
pub struct FontOption {
    pub name: String,
    pub font_family: String,
    pub category: Option<String>,
}

impl FontOption {
    pub fn to_json(&self) -> Value {
        let mut object = serde_json::Map::new();
        object.insert("name".into(), json!(self.name));
        object.insert("fontFamily".into(), json!(self.font_family));
        if let Some(category) = &self.category {
            object.insert("category".into(), json!(category));
        }
        Value::Object(object)
    }
}

const GENERIC_FAMILIES: [&str; 6] = [
    "serif",
    "sans-serif",
    "monospace",
    "cursive",
    "fantasy",
    "system-ui",
];

fn lower_trimmed(name: &str) -> String {
    js_trim(name).to_lowercase()
}

/// Selection core shared by `select_renderable_fonts` and the facade
/// wrapper. `can_render` returning `None` stops the walk with the name
/// that still needs probing; a rejected name is not marked seen, so it
/// is re-probed on every occurrence, as in TS.
fn select_renderable_names(
    names: &[String],
    embedded_families: Option<&[String]>,
    exclude: Option<&[String]>,
    can_render: &mut dyn FnMut(&str) -> Option<bool>,
) -> Result<Vec<String>, String> {
    let exclude: HashSet<String> = exclude
        .unwrap_or_default()
        .iter()
        .map(|name| lower_trimmed(name))
        .collect();
    let embedded: HashSet<String> = embedded_families
        .unwrap_or_default()
        .iter()
        .map(|name| lower_trimmed(name))
        .collect();

    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for raw in names {
        let name = js_trim(raw);
        let lower = name.to_lowercase();
        if name.is_empty() || GENERIC_FAMILIES.contains(&lower.as_str()) {
            continue;
        }
        if exclude.contains(&lower) || seen.contains(&lower) {
            continue;
        }
        if !embedded.contains(&lower) {
            match can_render(name) {
                Some(true) => {}
                Some(false) => continue,
                None => return Err(name.into()),
            }
        }
        seen.insert(lower);
        out.push(name.into());
    }
    Ok(out)
}

/// `selectRenderableFonts` with `canRender` and the css-fallback lookup
/// injected. Names are JS-trimmed and deduped case-insensitively.
pub fn select_renderable_fonts(
    names: &[String],
    embedded_families: Option<&[String]>,
    exclude: Option<&[String]>,
    can_render: impl Fn(&str) -> bool,
    css_fallback: impl Fn(&str) -> String,
) -> Vec<FontOption> {
    select_renderable_names(names, embedded_families, exclude, &mut |name| {
        Some(can_render(name))
    })
    .unwrap_or_default()
    .into_iter()
    .map(|name| FontOption {
        font_family: css_fallback(&name),
        name,
        category: Some("other".into()),
    })
    .collect()
}

/// Kept indices for `excludeFontsByName`: drop fonts already present
/// (case-insensitive, JS-trimmed), deduping the input.
fn exclude_indices(names: &[String], existing_names: &[String]) -> Vec<usize> {
    let existing: HashSet<String> = existing_names
        .iter()
        .map(|name| lower_trimmed(name))
        .collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for (index, name) in names.iter().enumerate() {
        let key = lower_trimmed(name);
        if existing.contains(&key) || seen.contains(&key) {
            continue;
        }
        seen.insert(key);
        out.push(index);
    }
    out
}

/// `excludeFontsByName`: drop fonts already present (case-insensitive,
/// JS-trimmed), deduping the input. Font objects pass through unchanged.
/// Divergence: a font without a string `name` throws in JS
/// (`f.name.trim`); here its key is the empty string.
pub fn exclude_fonts_by_name(fonts: Option<&[Value]>, existing_names: &[String]) -> Vec<Value> {
    let Some(fonts) = fonts.filter(|fonts| !fonts.is_empty()) else {
        return Vec::new();
    };
    let names: Vec<String> = fonts
        .iter()
        .map(|font| {
            font.get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .into()
        })
        .collect();
    exclude_indices(&names, existing_names)
        .into_iter()
        .map(|index| fonts[index].clone())
        .collect()
}

/// `normalizeFontFamilies`: strings expand to `'other'` options with no
/// CSS fallback chain, objects pass through unchanged, `None` stays
/// `None`. When `is_dev`, duplicate names produce the exact TS
/// `console.warn` strings (once per duplicated name) in the returned
/// warnings instead of being logged here.
pub fn normalize_font_families(
    font_families: Option<&[Value]>,
    is_dev: bool,
) -> Option<(Vec<Value>, Vec<String>)> {
    let font_families = font_families?;
    let normalized: Vec<Value> = font_families
        .iter()
        .map(|family| match family {
            Value::String(name) => json!({
                "name": name,
                "fontFamily": name,
                "category": "other",
            }),
            other => other.clone(),
        })
        .collect();
    let mut warnings = Vec::new();
    if is_dev {
        let mut warned: HashSet<Option<String>> = HashSet::new();
        let mut seen: HashSet<Option<String>> = HashSet::new();
        for family in &normalized {
            // TS keys the sets on f.name, which may be undefined (a
            // distinct key from the string "undefined"); the warning
            // then prints `undefined`.
            let key = family
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_owned);
            if seen.contains(&key) && !warned.contains(&key) {
                warnings.push(format!(
                    "[DocxEditor] Duplicate font name in fontFamilies: \"{}\"",
                    key.as_deref().unwrap_or("undefined")
                ));
                warned.insert(key.clone());
            }
            seen.insert(key);
        }
    }
    Some((normalized, warnings))
}

fn strings_from_json(json: &str) -> Vec<String> {
    serde_json::from_str::<Value>(json)
        .ok()
        .and_then(|value| value.as_array().cloned())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Facade wrapper for `selectRenderableFonts`: replays the selection
/// consuming `probe_results_json` (booleans) in order. Returns
/// `{"probe": <next name to probe>|null, "selected": [names]}`; the
/// facade probes, appends the result, and calls again until `probe`
/// is null, then fills `fontFamily` via the JS css-fallback lookup.
/// Non-string entries in the JSON arrays are dropped (TS would throw
/// on `name.trim`).
pub fn select_renderable_fonts_json(
    names_json: &str,
    embedded_json: &str,
    exclude_json: &str,
    probe_results_json: &str,
) -> String {
    let names = strings_from_json(names_json);
    let embedded = strings_from_json(embedded_json);
    let exclude = strings_from_json(exclude_json);
    let results: Vec<bool> = serde_json::from_str::<Value>(probe_results_json)
        .ok()
        .and_then(|value| value.as_array().cloned())
        .map(|items| items.iter().filter_map(Value::as_bool).collect())
        .unwrap_or_default();
    let mut consumed = 0;
    let outcome = select_renderable_names(&names, Some(&embedded), Some(&exclude), &mut |_| {
        let result = results.get(consumed).copied();
        if result.is_some() {
            consumed += 1;
        }
        result
    });
    match outcome {
        Ok(selected) => json!({"probe": Value::Null, "selected": selected}).to_string(),
        Err(probe) => json!({"probe": probe, "selected": Vec::<String>::new()}).to_string(),
    }
}

/// Facade wrapper for `excludeFontsByName`: takes the font names and
/// existing names as JSON string arrays, returns the kept indices so
/// the facade can return the original font objects.
pub fn exclude_fonts_by_name_json(names_json: &str, existing_json: &str) -> String {
    let names = strings_from_json(names_json);
    let existing = strings_from_json(existing_json);
    json!(exclude_indices(&names, &existing)).to_string()
}

/// Facade wrapper for `normalizeFontFamilies`: input entries are
/// `{"str": <string>}` or `{"name": <string|null>}` (null for a
/// missing/non-string `name`). Returns `{"expand": [bool], "warnings":
/// [string]}`; the facade expands string entries and keeps the
/// original objects, logging the warnings when `is_dev`.
pub fn normalize_font_families_json(input_json: &str, is_dev: bool) -> String {
    let entries: Vec<Value> = serde_json::from_str::<Value>(input_json)
        .ok()
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default();
    let input: Vec<Value> = entries
        .iter()
        .map(|entry| match entry.get("str").and_then(Value::as_str) {
            Some(name) => Value::String(name.into()),
            None => match entry.get("name").and_then(Value::as_str) {
                Some(name) => json!({"name": name}),
                None => json!({}),
            },
        })
        .collect();
    let warnings = normalize_font_families(Some(&input), is_dev)
        .map(|(_, warnings)| warnings)
        .unwrap_or_default();
    let expand: Vec<bool> = entries
        .iter()
        .map(|entry| entry.get("str").and_then(Value::as_str).is_some())
        .collect();
    json!({"expand": expand, "warnings": warnings}).to_string()
}

#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_select_renderable_fonts_json(
    names_json: &str,
    embedded_json: &str,
    exclude_json: &str,
    probe_results_json: &str,
) -> String {
    select_renderable_fonts_json(names_json, embedded_json, exclude_json, probe_results_json)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_exclude_fonts_by_name_json(names_json: &str, existing_json: &str) -> String {
    exclude_fonts_by_name_json(names_json, existing_json)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_normalize_font_families_json(input_json: &str, is_dev: bool) -> String {
    normalize_font_families_json(input_json, is_dev)
}
