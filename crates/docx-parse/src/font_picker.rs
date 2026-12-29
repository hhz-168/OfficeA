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

/// `selectRenderableFonts` with `canRender` and the css-fallback lookup
/// injected. Names are JS-trimmed, deduped case-insensitively, and a
/// name is only marked seen once accepted, so a rejected name is
/// re-probed on every occurrence, as in TS.
pub fn select_renderable_fonts(
    names: &[String],
    embedded_families: Option<&[String]>,
    exclude: Option<&[String]>,
    can_render: impl Fn(&str) -> bool,
    css_fallback: impl Fn(&str) -> String,
) -> Vec<FontOption> {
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
        if !embedded.contains(&lower) && !can_render(name) {
            continue;
        }
        seen.insert(lower);
        out.push(FontOption {
            name: name.into(),
            font_family: css_fallback(name),
            category: Some("other".into()),
        });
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
    let existing: HashSet<String> = existing_names
        .iter()
        .map(|name| lower_trimmed(name))
        .collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for font in fonts {
        let key = lower_trimmed(font.get("name").and_then(Value::as_str).unwrap_or(""));
        if existing.contains(&key) || seen.contains(&key) {
            continue;
        }
        seen.insert(key);
        out.push(font.clone());
    }
    out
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
