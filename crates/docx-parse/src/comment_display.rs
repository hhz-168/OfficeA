//! Port of `packages/docx/src/utils/comments.ts` (comment display helpers)
//! plus its dependency `shared/office-session/commentBodyText.ts`.
//!
//! `formatDate` is intentionally NOT ported: it formats through
//! `Date#toLocaleString(undefined, …)`, whose output depends on the host
//! locale and time zone (ICU data). There is no deterministic Rust
//! equivalent to parity-test against; it stays JS glue until pan decides
//! on a locale strategy. The `TrackedChangeEntry` interface is type-only.
//!
//! Strings that JS slices by UTF-16 code unit (`getInitials`,
//! `truncateText`) can produce lone surrogates, which a Rust `String`
//! cannot hold. The `*_utf16` variants are exact; the `String` variants
//! are lossy (`U+FFFD` for a split surrogate pair).

use serde_json::Value;

use crate::color::js_trim;

fn js_trim_end(value: &str) -> &str {
    value.trim_end_matches(crate::color::is_js_whitespace_char)
}

/// `plainTextFromValue` from `shared/office-session/commentBodyText.ts`.
///
/// Divergence: a `tableRow` whose `cells` is present but not an array
/// throws in JS (`cells.map is not a function`); here it yields the
/// empty-cell row `"\n"`, matching the absent-`cells` path.
pub fn plain_text_from_value(value: Option<&Value>) -> String {
    let Some(value) = value else {
        return String::new();
    };
    match value {
        Value::Null => String::new(),
        Value::Array(items) => items
            .iter()
            .map(|item| plain_text_from_value(Some(item)))
            .collect(),
        Value::Object(node) => {
            let field = |key: &str| node.get(key);
            match field("type").and_then(Value::as_str) {
                Some("text") => field("text").and_then(Value::as_str).unwrap_or("").into(),
                Some("tab") => "\t".into(),
                Some("break") => "\n".into(),
                Some("softHyphen") => "\u{00ad}".into(),
                Some("noBreakHyphen") => "\u{2011}".into(),
                Some("symbol") => field("char").and_then(Value::as_str).unwrap_or("").into(),
                Some("paragraph") => format!("{}\n", plain_text_from_value(field("content"))),
                Some("run" | "inlineSdt" | "blockSdt") => plain_text_from_value(field("content")),
                Some("hyperlink") => {
                    plain_text_from_value(field("structuredChildren").or_else(|| field("children")))
                }
                Some("simpleField") => {
                    let rich = field("structuredResult");
                    plain_text_from_value(
                        rich.and_then(|r| r.get("inline"))
                            .or_else(|| rich.and_then(|r| r.get("blocks")))
                            .or_else(|| field("content")),
                    )
                }
                Some("complexField") => {
                    let rich = field("structuredResult");
                    plain_text_from_value(
                        rich.and_then(|r| r.get("inline"))
                            .or_else(|| rich.and_then(|r| r.get("blocks")))
                            .or_else(|| field("fieldResult")),
                    )
                }
                Some("table") => plain_text_from_value(field("rows")),
                Some("tableRow") => {
                    let cells = field("cells")
                        .and_then(Value::as_array)
                        .map(|cells| {
                            cells
                                .iter()
                                .map(|cell| plain_text_from_value(Some(cell)))
                                .collect::<Vec<_>>()
                                .join("\t")
                        })
                        .unwrap_or_default();
                    format!("{cells}\n")
                }
                Some("tableCell") => js_trim_end(&plain_text_from_value(field("content"))).into(),
                _ => String::new(),
            }
        }
        _ => String::new(),
    }
}

/// `commentBodyText`: a raw string body passes through; anything else is
/// projected with [`plain_text_from_value`] and one trailing `\n` removed.
pub fn comment_body_text(body: Option<&Value>) -> String {
    if let Some(Value::String(text)) = body {
        return text.clone();
    }
    let text = plain_text_from_value(body);
    text.strip_suffix('\n').unwrap_or(&text).into()
}

/// `getCommentText`: plain text of the comment paragraphs, JS-trimmed.
pub fn get_comment_text(paragraphs: Option<&Value>) -> String {
    js_trim(&plain_text_from_value(paragraphs)).into()
}

/// `getRichCommentText`: prefer a non-empty `blockContent` projection.
pub fn get_rich_comment_text(content: Option<&Value>, block_content: Option<&Value>) -> String {
    let rich = matches!(block_content, Some(Value::Array(items)) if !items.is_empty());
    get_comment_text(if rich { block_content } else { content })
}

/// Exact `getInitials` as UTF-16 code units: split on JS `\s+`, take the
/// first code unit of each word (empty words contribute nothing), join,
/// `toUpperCase`, then `slice(0, 2)` by code unit.
pub fn get_initials_utf16(name: &str) -> Vec<u16> {
    // w[0] is the first UTF-16 code unit of each word; for an astral
    // char that is a lone high surrogate, which toUpperCase leaves as is.
    // Empty words (leading separator, empty name) contribute nothing:
    // ''.split(/\s+/) is [''], whose [0] is undefined and joins as ''.
    let mut first_units: Vec<u16> = Vec::new();
    let mut word_start = true;
    for c in name.chars() {
        if crate::color::is_js_whitespace_char(c) {
            word_start = true;
        } else {
            if word_start {
                let mut buffer = [0u16; 2];
                first_units.push(c.encode_utf16(&mut buffer)[0]);
            }
            word_start = false;
        }
    }
    let mut upper: Vec<u16> = Vec::new();
    for decoded in char::decode_utf16(first_units) {
        match decoded {
            Ok(c) => {
                for upper_char in c.to_uppercase() {
                    let mut buffer = [0u16; 2];
                    upper.extend_from_slice(upper_char.encode_utf16(&mut buffer));
                }
            }
            Err(error) => upper.push(error.unpaired_surrogate()),
        }
    }
    upper.into_iter().take(2).collect()
}

/// `getInitials`, lossy where JS would return a lone surrogate.
pub fn get_initials(name: &str) -> String {
    String::from_utf16_lossy(&get_initials_utf16(name))
}

const AVATAR_COLORS: [&str; 12] = [
    "#6DCCB1", "#79AAD9", "#EE789D", "#A987D1", "#E6A85F", "#F2CC8F", "#68B3A2", "#B07AA1",
    "#59A14F", "#FF9DA7", "#E15759", "#76B7B2",
];

/// JS `ToInt32` for the `<<` in the avatar hash.
fn to_int32(value: f64) -> i32 {
    if !value.is_finite() || value == 0.0 {
        return 0;
    }
    let modulo = value.trunc() % 4_294_967_296.0;
    let modulo = if modulo < 0.0 {
        modulo + 4_294_967_296.0
    } else {
        modulo
    };
    if modulo >= 2_147_483_648.0 {
        (modulo - 4_294_967_296.0) as i32
    } else {
        modulo as i32
    }
}

/// `getAvatarColor`: Kibana-style palette, deterministic per author name.
/// The hash is a JS number: `hash = code + ((hash << 5) - hash)`, where
/// `<<` truncates to int32 each round but the subtraction is f64.
pub fn get_avatar_color(name: &str) -> &'static str {
    let mut hash = 0.0f64;
    for unit in name.encode_utf16() {
        hash = f64::from(unit) + (f64::from(to_int32(hash) << 5) - hash);
    }
    AVATAR_COLORS[(hash.abs() % AVATAR_COLORS.len() as f64) as usize]
}

/// `getReviewColor`. Returns `None` where JS returns `undefined`: a
/// non-integer or NaN `palette_index` indexes the palette with a
/// non-integer key. An empty `color` is falsy and falls through.
pub fn get_review_color(
    name: Option<&str>,
    color: Option<&str>,
    palette_index: Option<f64>,
) -> Option<String> {
    if let Some(color) = color.filter(|c| !c.is_empty()) {
        return Some(color.into());
    }
    if let Some(palette_index) = palette_index {
        let len = AVATAR_COLORS.len() as f64;
        let index = ((palette_index % len) + len) % len;
        if index.fract() == 0.0 && index.is_finite() {
            return Some(AVATAR_COLORS[index as usize].into());
        }
        return None;
    }
    Some(get_avatar_color(name.unwrap_or("")).into())
}

/// `getCommentSemanticId` for a string or number id. The regex has no
/// `u` flag, so it replaces per UTF-16 code unit (an astral char becomes
/// two `-`). Number ids format via JS number-to-string (`ryu-js`).
/// Divergence: other JSON types stringify as in JS for bool/null, but
/// objects/arrays use their JSON text instead of `[object Object]`/join.
pub fn get_comment_semantic_id(comment_id: &Value) -> String {
    let raw = match comment_id {
        Value::String(text) => text.clone(),
        Value::Number(number) => {
            let mut buffer = ryu_js::Buffer::new();
            buffer.format(number.as_f64().unwrap_or(f64::NAN)).into()
        }
        Value::Bool(flag) => flag.to_string(),
        Value::Null => "null".into(),
        other => other.to_string(),
    };
    let replaced: String = raw
        .encode_utf16()
        .map(|unit| {
            let byte = u8::try_from(unit).unwrap_or(0);
            if unit < 128 && (byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-') {
                char::from(byte)
            } else {
                '-'
            }
        })
        .collect();
    format!("oox-comment-{replaced}")
}

/// Exact `truncateText` as UTF-16 code units. `max_length` keeps JS
/// semantics: the length comparison is numeric, and `slice` applies
/// `ToIntegerOrInfinity` (truncation, negatives count from the end,
/// NaN becomes 0).
pub fn truncate_text_utf16(text: &str, max_length: f64) -> Vec<u16> {
    let units: Vec<u16> = text.encode_utf16().collect();
    if (units.len() as f64) > max_length {
        let end = if max_length.is_nan() {
            0
        } else if max_length == f64::INFINITY {
            units.len()
        } else if max_length == f64::NEG_INFINITY {
            0
        } else {
            let truncated = max_length.trunc();
            if truncated < 0.0 {
                (units.len() as f64 + truncated).max(0.0) as usize
            } else {
                (truncated as usize).min(units.len())
            }
        };
        let mut out: Vec<u16> = units.into_iter().take(end).collect();
        out.extend("...".encode_utf16());
        out
    } else {
        units
    }
}

/// `truncateText` with the TS default `maxLength = 50`, lossy where JS
/// would return a lone surrogate.
pub fn truncate_text(text: &str, max_length: Option<f64>) -> String {
    String::from_utf16_lossy(&truncate_text_utf16(text, max_length.unwrap_or(50.0)))
}

// Facade boundary (stage 2-3 D7 follow-up): JSON wrappers matching the
// wasm/native marshalling. `absent` distinguishes JS `undefined` from
// JSON `null`, which the projections treat alike but the facade keeps
// explicit. Cyclic/BigInt inputs throw at `JSON.stringify` in the
// facade; lone surrogates cross as U+FFFD except in the UTF-16 exports.

fn parse_opt(json: &str, absent: bool) -> Option<Value> {
    if absent {
        None
    } else {
        serde_json::from_str(json).ok()
    }
}

pub fn comment_text_json(paragraphs_json: &str, absent: bool) -> String {
    get_comment_text(parse_opt(paragraphs_json, absent).as_ref())
}

pub fn rich_comment_text_json(
    content_json: &str,
    content_absent: bool,
    block_content_json: &str,
    block_content_absent: bool,
) -> String {
    get_rich_comment_text(
        parse_opt(content_json, content_absent).as_ref(),
        parse_opt(block_content_json, block_content_absent).as_ref(),
    )
}

pub fn comment_body_text_json(body_json: &str, absent: bool) -> String {
    comment_body_text(parse_opt(body_json, absent).as_ref())
}

pub fn review_color_flat(
    has_name: bool,
    name: &str,
    has_color: bool,
    color: &str,
    has_palette_index: bool,
    palette_index: f64,
) -> Option<String> {
    get_review_color(
        has_name.then_some(name),
        has_color.then_some(color),
        has_palette_index.then_some(palette_index),
    )
}

pub fn comment_semantic_id_str(comment_id: &str) -> String {
    get_comment_semantic_id(&Value::String(comment_id.into()))
}

pub fn comment_semantic_id_num(comment_id: f64) -> String {
    match serde_json::Number::from_f64(comment_id) {
        Some(number) => get_comment_semantic_id(&Value::Number(number)),
        None => comment_semantic_id_str(if comment_id.is_nan() {
            "NaN"
        } else if comment_id > 0.0 {
            "Infinity"
        } else {
            "-Infinity"
        }),
    }
}

pub fn truncate_text_flat(text: &str, has_max_length: bool, max_length: f64) -> Vec<u16> {
    truncate_text_utf16(text, if has_max_length { max_length } else { 50.0 })
}

#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_get_comment_text_json(paragraphs_json: &str, absent: bool) -> String {
    comment_text_json(paragraphs_json, absent)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_get_rich_comment_text_json(
    content_json: &str,
    content_absent: bool,
    block_content_json: &str,
    block_content_absent: bool,
) -> String {
    rich_comment_text_json(
        content_json,
        content_absent,
        block_content_json,
        block_content_absent,
    )
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_comment_body_text_json(body_json: &str, absent: bool) -> String {
    comment_body_text_json(body_json, absent)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_get_initials_utf16(name: &str) -> Vec<u16> {
    get_initials_utf16(name)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_get_avatar_color(name: &str) -> String {
    get_avatar_color(name).into()
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_get_review_color(
    has_name: bool,
    name: &str,
    has_color: bool,
    color: &str,
    has_palette_index: bool,
    palette_index: f64,
) -> Option<String> {
    review_color_flat(
        has_name,
        name,
        has_color,
        color,
        has_palette_index,
        palette_index,
    )
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_get_comment_semantic_id_str(comment_id: &str) -> String {
    comment_semantic_id_str(comment_id)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_get_comment_semantic_id_num(comment_id: f64) -> String {
    comment_semantic_id_num(comment_id)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_truncate_text_utf16(text: &str, has_max_length: bool, max_length: f64) -> Vec<u16> {
    truncate_text_flat(text, has_max_length, max_length)
}
