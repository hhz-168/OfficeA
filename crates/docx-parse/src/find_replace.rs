//! Port of the pure core of `packages/docx/src/utils/findReplace.ts`.
//! `scrollToMatch` stays JS DOM glue. Offsets are UTF-16 code units, as in
//! JS. `useRegex` patterns are carried as source/flags only: executing an
//! arbitrary JS RegExp needs a JS regex engine, so `replace_all_in_content`
//! leaves content unchanged for regex patterns (the TS option is marked
//! future and has no caller). Invalid regex sources are likewise not
//! rejected here, where JS `new RegExp` would throw and return null.

use serde_json::Value;

use crate::color::js_trim;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindOptions {
    pub match_case: bool,
    pub match_whole_word: bool,
    pub use_regex: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchPattern {
    pub source: String,
    pub flags: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FindMatch {
    pub paragraph_index: f64,
    pub content_index: usize,
    pub start_offset: usize,
    pub end_offset: usize,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FindResult {
    pub matches: Vec<FindMatch>,
    pub total_count: f64,
    pub current_index: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightOptions {
    pub current_match_color: String,
    pub other_match_color: String,
}

pub fn create_default_find_options() -> FindOptions {
    FindOptions {
        match_case: false,
        match_whole_word: false,
        use_regex: false,
    }
}

pub fn escape_regex_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        if matches!(
            ch,
            '.' | '*' | '+' | '?' | '^' | '$' | '{' | '}' | '(' | ')' | '|' | '[' | ']' | '\\'
        ) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

pub fn create_search_pattern(search_text: &str, options: FindOptions) -> Option<SearchPattern> {
    if search_text.is_empty() {
        return None;
    }
    let mut pattern = if options.use_regex {
        search_text.to_owned()
    } else {
        escape_regex_string(search_text)
    };
    if options.match_whole_word {
        pattern = format!("\\b{pattern}\\b");
    }
    Some(SearchPattern {
        source: pattern,
        flags: if options.match_case { "g" } else { "gi" }.to_owned(),
    })
}

fn is_word_unit(unit: u16) -> bool {
    u8::try_from(unit).is_ok_and(|b| b.is_ascii_alphanumeric()) || unit == b'_' as u16
}

/// JS non-Unicode RegExp Canonicalize for the `i` flag.
fn canonicalize(unit: u16) -> u16 {
    let Some(ch) = char::from_u32(u32::from(unit)) else {
        return unit;
    };
    let mut upper = ch.to_uppercase();
    let Some(first) = upper.next() else {
        return unit;
    };
    if upper.next().is_some() {
        return unit;
    }
    let code = first as u32;
    if unit >= 128 && code < 128 {
        return unit;
    }
    u16::try_from(code).unwrap_or(unit)
}

fn units_match(content: &[u16], needle: &[u16], at: usize, match_case: bool) -> bool {
    needle.iter().enumerate().all(|(i, &want)| {
        let got = content[at + i];
        got == want || (!match_case && canonicalize(got) == canonicalize(want))
    })
}

fn scan_literal(
    content: &[u16],
    needle: &[u16],
    match_case: bool,
    whole_word: bool,
) -> Vec<(usize, usize)> {
    let mut matches = Vec::new();
    if needle.is_empty() || needle.len() > content.len() {
        return matches;
    }
    let mut at = 0;
    while at + needle.len() <= content.len() {
        let boundary = |pos: usize| {
            let before = pos > 0 && is_word_unit(content[pos - 1]);
            let after = pos < content.len() && is_word_unit(content[pos]);
            before != after
        };
        let boundary_ok = !whole_word || (boundary(at) && boundary(at + needle.len()));
        if boundary_ok && units_match(content, needle, at, match_case) {
            matches.push((at, at + needle.len()));
            at += needle.len();
        } else {
            at += 1;
        }
    }
    matches
}

pub fn find_all_matches_utf16(
    content: &[u16],
    search_text: &[u16],
    options: FindOptions,
) -> Vec<(usize, usize)> {
    if content.is_empty() || search_text.is_empty() {
        return Vec::new();
    }
    // TS lowercases the needle first, then still applies the `i` flag.
    let needle: Vec<u16> = if options.match_case {
        search_text.to_vec()
    } else {
        String::from_utf16_lossy(search_text)
            .to_lowercase()
            .encode_utf16()
            .collect()
    };
    scan_literal(
        content,
        &needle,
        options.match_case,
        options.match_whole_word,
    )
}

pub fn find_all_matches(
    content: &str,
    search_text: &str,
    options: FindOptions,
) -> Vec<(usize, usize)> {
    let content: Vec<u16> = content.encode_utf16().collect();
    let search: Vec<u16> = search_text.encode_utf16().collect();
    find_all_matches_utf16(&content, &search, options)
}

fn substitution(replace: &[u16], content: &[u16], start: usize, end: usize) -> Vec<u16> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < replace.len() {
        if replace[i] == b'$' as u16 && i + 1 < replace.len() {
            match replace[i + 1] as u8 as char {
                '$' => {
                    out.push(b'$' as u16);
                    i += 2;
                    continue;
                }
                '&' => {
                    out.extend_from_slice(&content[start..end]);
                    i += 2;
                    continue;
                }
                '`' => {
                    out.extend_from_slice(&content[..start]);
                    i += 2;
                    continue;
                }
                '\'' => {
                    out.extend_from_slice(&content[end..]);
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        out.push(replace[i]);
        i += 1;
    }
    out
}

pub fn replace_all_in_content(
    content: &str,
    search_text: &str,
    replace_text: &str,
    options: FindOptions,
) -> String {
    if create_search_pattern(search_text, options).is_none() || options.use_regex {
        return content.to_owned();
    }
    let content_units: Vec<u16> = content.encode_utf16().collect();
    let needle: Vec<u16> = search_text.encode_utf16().collect();
    let replace: Vec<u16> = replace_text.encode_utf16().collect();
    let matches = scan_literal(
        &content_units,
        &needle,
        options.match_case,
        options.match_whole_word,
    );
    let mut out: Vec<u16> = Vec::new();
    let mut last = 0;
    for (start, end) in matches {
        out.extend_from_slice(&content_units[last..start]);
        out.extend(substitution(&replace, &content_units, start, end));
        last = end;
    }
    out.extend_from_slice(&content_units[last..]);
    String::from_utf16_lossy(&out)
}

pub struct ReplaceFirst {
    pub content: String,
    pub replaced: bool,
    pub match_start: f64,
    pub match_end: f64,
}

pub fn replace_first_in_content(
    content: &str,
    search_text: &str,
    replace_text: &str,
    options: FindOptions,
    start_index: f64,
) -> ReplaceFirst {
    let matches = find_all_matches(content, search_text, options);
    let chosen = matches
        .iter()
        .find(|(start, _)| *start as f64 >= start_index)
        .or_else(|| matches.first());
    let Some(&(start, end)) = chosen else {
        return ReplaceFirst {
            content: content.to_owned(),
            replaced: false,
            match_start: -1.0,
            match_end: -1.0,
        };
    };
    let units: Vec<u16> = content.encode_utf16().collect();
    let replace: Vec<u16> = replace_text.encode_utf16().collect();
    let mut out: Vec<u16> = Vec::new();
    out.extend_from_slice(&units[..start]);
    out.extend_from_slice(&replace);
    out.extend_from_slice(&units[end..]);
    ReplaceFirst {
        content: String::from_utf16_lossy(&out),
        replaced: true,
        match_start: start as f64,
        match_end: (start + replace.len()) as f64,
    }
}

pub fn get_match_count_text(result: Option<&FindResult>) -> String {
    let Some(result) = result else {
        return String::new();
    };
    if result.total_count == 0.0 {
        return "No results".to_owned();
    }
    if result.total_count == 1.0 {
        return "1 match".to_owned();
    }
    format!(
        "{} of {} matches",
        js_number(result.current_index + 1.0),
        js_number(result.total_count)
    )
}

fn js_number(value: f64) -> String {
    let mut buffer = ryu_js::Buffer::new();
    buffer.format(value).to_owned()
}

pub fn is_empty_search(search_text: &str) -> bool {
    search_text.is_empty() || js_trim(search_text).is_empty()
}

pub fn get_default_highlight_options() -> HighlightOptions {
    HighlightOptions {
        current_match_color: "#FFFF00".to_owned(),
        other_match_color: "#FFFFAA".to_owned(),
    }
}

fn node_type(node: &Value) -> Option<&str> {
    node.get("type").and_then(Value::as_str)
}

fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|v| v != 0.0 && !v.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

fn children<'a>(node: &'a Value, key: &str) -> &'a [Value] {
    node.get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn run_text(run: &Value) -> String {
    if !truthy(run.get("content")) {
        return String::new();
    }
    let mut text = String::new();
    for item in children(run, "content") {
        match node_type(item) {
            Some("text") => {
                if let Some(value) = item.get("text").and_then(Value::as_str) {
                    text.push_str(value);
                }
            }
            Some("tab") => text.push('\t'),
            Some("break")
                if item.get("breakType").and_then(Value::as_str) == Some("textWrapping") =>
            {
                text.push('\n');
            }
            _ => {}
        }
    }
    text
}

fn paragraph_plain_text(paragraph: &Value) -> String {
    if !truthy(paragraph.get("content")) {
        return String::new();
    }
    let mut text = String::new();
    for item in children(paragraph, "content") {
        match node_type(item) {
            Some("run") => text.push_str(&run_text(item)),
            Some("hyperlink") => {
                for child in children(item, "children") {
                    if node_type(child) == Some("run") {
                        text.push_str(&run_text(child));
                    }
                }
            }
            _ => {}
        }
    }
    text
}

fn content_at_offset(paragraph: &Value, offset: usize) -> (usize, usize) {
    if !truthy(paragraph.get("content")) {
        return (0, offset);
    }
    let content = children(paragraph, "content");
    let mut current = 0usize;
    for (index, item) in content.iter().enumerate() {
        let item_text = match node_type(item) {
            Some("run") => run_text(item),
            Some("hyperlink") => children(item, "children")
                .iter()
                .filter(|child| node_type(child) == Some("run"))
                .map(run_text)
                .collect(),
            _ => String::new(),
        };
        let length = item_text.encode_utf16().count();
        if current + length > offset {
            return (index, offset - current);
        }
        current += length;
    }
    (content.len().saturating_sub(1), 0)
}

pub fn find_in_paragraph(
    paragraph: &Value,
    search_text: &str,
    options: FindOptions,
    paragraph_index: f64,
) -> Vec<FindMatch> {
    let paragraph_text = paragraph_plain_text(paragraph);
    if paragraph_text.is_empty() {
        return Vec::new();
    }
    let units: Vec<u16> = paragraph_text.encode_utf16().collect();
    find_all_matches(&paragraph_text, search_text, options)
        .into_iter()
        .map(|(start, end)| {
            let (content_index, offset) = content_at_offset(paragraph, start);
            FindMatch {
                paragraph_index,
                content_index,
                start_offset: offset,
                end_offset: offset + (end - start),
                text: String::from_utf16_lossy(&units[start..end]),
            }
        })
        .collect()
}

pub fn find_in_document(
    document: &Value,
    search_text: &str,
    options: FindOptions,
) -> Vec<FindMatch> {
    if search_text.is_empty() {
        return Vec::new();
    }
    let body = document
        .get("package")
        .and_then(|package| package.get("document"));
    let Some(body) = body.filter(|body| truthy(body.get("content"))) else {
        return Vec::new();
    };
    let mut matches = Vec::new();
    let mut paragraph_index = 0.0;
    for block in children(body, "content") {
        if node_type(block) == Some("paragraph") {
            matches.extend(find_in_paragraph(
                block,
                search_text,
                options,
                paragraph_index,
            ));
            paragraph_index += 1.0;
        }
    }
    matches
}

// D7 facade wrappers. Text crosses as UTF-16 units where offsets or
// lone surrogates matter; document/paragraph trees cross as JSON, so
// cyclic or BigInt values throw in JS before the call and undefined
// fields are dropped, as with the other JSON facades.

pub fn escape_regex_string_utf16(value: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(value.len());
    for &unit in value {
        if matches!(
            unit as u8 as char,
            '.' | '*' | '+' | '?' | '^' | '$' | '{' | '}' | '(' | ')' | '|' | '[' | ']' | '\\'
        ) && unit < 128
        {
            out.push(b'\\' as u16);
        }
        out.push(unit);
    }
    out
}

pub fn create_search_pattern_json(
    search_text: &str,
    match_case: bool,
    match_whole_word: bool,
    use_regex: bool,
) -> String {
    let options = FindOptions {
        match_case,
        match_whole_word,
        use_regex,
    };
    match create_search_pattern(search_text, options) {
        Some(pattern) => serde_json::json!({
            "source": pattern.source,
            "flags": pattern.flags,
        })
        .to_string(),
        None => "null".to_owned(),
    }
}

pub fn find_all_matches_flat(
    content: &[u16],
    search_text: &[u16],
    match_case: bool,
    match_whole_word: bool,
) -> Vec<u32> {
    let options = FindOptions {
        match_case,
        match_whole_word,
        use_regex: false,
    };
    find_all_matches_utf16(content, search_text, options)
        .into_iter()
        .flat_map(|(start, end)| [start as u32, end as u32])
        .collect()
}

pub fn replace_all_utf16(
    content: &[u16],
    search_text: &[u16],
    replace_text: &[u16],
    match_case: bool,
    match_whole_word: bool,
) -> Vec<u16> {
    if search_text.is_empty() {
        return content.to_vec();
    }
    let matches = scan_literal(content, search_text, match_case, match_whole_word);
    let mut out: Vec<u16> = Vec::new();
    let mut last = 0;
    for (start, end) in matches {
        out.extend_from_slice(&content[last..start]);
        out.extend(substitution(replace_text, content, start, end));
        last = end;
    }
    out.extend_from_slice(&content[last..]);
    out
}

pub fn replace_first_utf16(
    content: &[u16],
    search_text: &[u16],
    replace_text: &[u16],
    match_case: bool,
    match_whole_word: bool,
    start_index: f64,
) -> Vec<f64> {
    let options = FindOptions {
        match_case,
        match_whole_word,
        use_regex: false,
    };
    let matches = find_all_matches_utf16(content, search_text, options);
    let chosen = matches
        .iter()
        .find(|(start, _)| *start as f64 >= start_index)
        .or_else(|| matches.first());
    let Some(&(start, end)) = chosen else {
        let mut out = vec![0.0, -1.0, -1.0];
        out.extend(content.iter().map(|&unit| f64::from(unit)));
        return out;
    };
    let mut units: Vec<u16> = Vec::new();
    units.extend_from_slice(&content[..start]);
    units.extend_from_slice(replace_text);
    units.extend_from_slice(&content[end..]);
    let mut out = vec![1.0, start as f64, (start + replace_text.len()) as f64];
    out.extend(units.iter().map(|&unit| f64::from(unit)));
    out
}

pub fn get_match_count_text_parts(
    has_result: bool,
    total_count: f64,
    current_index: f64,
) -> String {
    if !has_result {
        return get_match_count_text(None);
    }
    get_match_count_text(Some(&FindResult {
        matches: Vec::new(),
        total_count,
        current_index,
    }))
}

fn matches_json(matches: &[FindMatch]) -> String {
    let values: Vec<Value> = matches
        .iter()
        .map(|m| {
            serde_json::json!({
                "paragraphIndex": m.paragraph_index,
                "contentIndex": m.content_index,
                "startOffset": m.start_offset,
                "endOffset": m.end_offset,
                "text": m.text,
            })
        })
        .collect();
    Value::Array(values).to_string()
}

pub fn find_in_paragraph_json(
    paragraph_json: &str,
    search_text: &str,
    match_case: bool,
    match_whole_word: bool,
    paragraph_index: f64,
) -> String {
    let paragraph: Value = serde_json::from_str(paragraph_json).unwrap_or(Value::Null);
    let options = FindOptions {
        match_case,
        match_whole_word,
        use_regex: false,
    };
    matches_json(&find_in_paragraph(
        &paragraph,
        search_text,
        options,
        paragraph_index,
    ))
}

pub fn find_in_document_json(
    document_json: &str,
    search_text: &str,
    match_case: bool,
    match_whole_word: bool,
) -> String {
    let document: Value = serde_json::from_str(document_json).unwrap_or(Value::Null);
    let options = FindOptions {
        match_case,
        match_whole_word,
        use_regex: false,
    };
    matches_json(&find_in_document(&document, search_text, options))
}

#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_escape_regex_string_utf16(value: &[u16]) -> Vec<u16> {
    escape_regex_string_utf16(value)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_create_search_pattern_json(
    search_text: &str,
    match_case: bool,
    match_whole_word: bool,
    use_regex: bool,
) -> String {
    create_search_pattern_json(search_text, match_case, match_whole_word, use_regex)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_find_all_matches_utf16(
    content: &[u16],
    search_text: &[u16],
    match_case: bool,
    match_whole_word: bool,
) -> Vec<u32> {
    find_all_matches_flat(content, search_text, match_case, match_whole_word)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_replace_all_in_content_utf16(
    content: &[u16],
    search_text: &[u16],
    replace_text: &[u16],
    match_case: bool,
    match_whole_word: bool,
) -> Vec<u16> {
    replace_all_utf16(
        content,
        search_text,
        replace_text,
        match_case,
        match_whole_word,
    )
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_replace_first_in_content_utf16(
    content: &[u16],
    search_text: &[u16],
    replace_text: &[u16],
    match_case: bool,
    match_whole_word: bool,
    start_index: f64,
) -> Vec<f64> {
    replace_first_utf16(
        content,
        search_text,
        replace_text,
        match_case,
        match_whole_word,
        start_index,
    )
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_get_match_count_text(has_result: bool, total_count: f64, current_index: f64) -> String {
    get_match_count_text_parts(has_result, total_count, current_index)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_is_empty_search(search_text: &str) -> bool {
    is_empty_search(search_text)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_find_in_paragraph_json(
    paragraph_json: &str,
    search_text: &str,
    match_case: bool,
    match_whole_word: bool,
    paragraph_index: f64,
) -> String {
    find_in_paragraph_json(
        paragraph_json,
        search_text,
        match_case,
        match_whole_word,
        paragraph_index,
    )
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_find_in_document_json(
    document_json: &str,
    search_text: &str,
    match_case: bool,
    match_whole_word: bool,
) -> String {
    find_in_document_json(document_json, search_text, match_case, match_whole_word)
}
