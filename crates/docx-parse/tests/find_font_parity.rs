//! Parity against golden output generated from the TS originals
//! (`tests/fixtures/generate-find-font-golden.ts`).

use docx_parse::find_replace::{
    FindOptions, FindResult, create_default_find_options, create_search_pattern,
    escape_regex_string, find_all_matches, find_in_document, find_in_paragraph,
    get_default_highlight_options, get_match_count_text, is_empty_search, replace_all_in_content,
    replace_first_in_content,
};
use docx_parse::font_extractor::{extract_fonts, extract_fonts_from_package, get_font_summary};
use docx_parse::font_resolver::{
    FontCategory, build_font_family_string, get_google_font_equivalent, get_google_fonts_to_load,
    has_google_font_equivalent, resolve_font_family, resolve_theme_font,
    resolve_word_family_substitute,
};
use serde_json::{Value, json};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/find-font-golden.json")).expect("golden json")
}

fn cases<'a>(value: &'a Value, key: &str) -> &'a Vec<Value> {
    value[key].as_array().expect("array")
}

fn text(value: &Value) -> &str {
    value.as_str().expect("string")
}

fn options(value: &Value) -> FindOptions {
    FindOptions {
        match_case: value["matchCase"].as_bool().unwrap_or(false),
        match_whole_word: value["matchWholeWord"].as_bool().unwrap_or(false),
        use_regex: value["useRegex"].as_bool().unwrap_or(false),
    }
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .expect("array")
        .iter()
        .map(|item| text(item).to_owned())
        .collect()
}

#[test]
fn find_replace_parity() {
    let golden = golden();
    for case in cases(&golden, "findAll") {
        let got: Vec<Value> = find_all_matches(
            text(&case["content"]),
            text(&case["search"]),
            options(&case["options"]),
        )
        .into_iter()
        .map(|(start, end)| json!({ "start": start, "end": end }))
        .collect();
        assert_eq!(Value::Array(got), case["out"], "findAll {case}");
    }
    for case in cases(&golden, "replaceAll") {
        let got = replace_all_in_content(
            text(&case["content"]),
            text(&case["search"]),
            text(&case["replace"]),
            options(&case["options"]),
        );
        assert_eq!(got, text(&case["out"]), "replaceAll {case}");
    }
    for case in cases(&golden, "replaceFirst") {
        let got = replace_first_in_content(
            text(&case["content"]),
            text(&case["search"]),
            text(&case["replace"]),
            options(&case["options"]),
            case["startIndex"].as_f64().expect("startIndex"),
        );
        assert_eq!(
            got.content,
            text(&case["out"]["content"]),
            "replaceFirst {case}"
        );
        assert_eq!(
            got.replaced,
            case["out"]["replaced"].as_bool().expect("replaced"),
            "replaceFirst {case}"
        );
        assert_eq!(
            got.match_start,
            case["out"]["matchStart"].as_f64().expect("matchStart"),
            "replaceFirst {case}"
        );
        assert_eq!(
            got.match_end,
            case["out"]["matchEnd"].as_f64().expect("matchEnd"),
            "replaceFirst {case}"
        );
    }
    for case in cases(&golden, "patterns") {
        let got = create_search_pattern(text(&case["search"]), options(&case["options"]));
        let got = got.map(|pattern| json!({ "source": pattern.source, "flags": pattern.flags }));
        assert_eq!(got.unwrap_or(Value::Null), case["out"], "patterns {case}");
    }
    let misc = &golden["misc"];
    let defaults = create_default_find_options();
    assert_eq!(
        json!({
            "matchCase": defaults.match_case,
            "matchWholeWord": defaults.match_whole_word,
            "useRegex": defaults.use_regex,
        }),
        misc["defaults"]
    );
    let highlight = get_default_highlight_options();
    assert_eq!(
        json!({
            "currentMatchColor": highlight.current_match_color,
            "otherMatchColor": highlight.other_match_color,
        }),
        misc["highlight"]
    );
    let searches = [
        "hello",
        "aa",
        "cat",
        "a.b",
        "istanbul",
        "İ",
        "secret",
        "ſ",
        "kelvin",
        "K",
        "strasse",
        "straße",
        "😀",
        "smile",
        "word",
        "here",
        "",
        "x",
        "the",
        "123",
        "it's",
        "ünïcödé",
        "a*b",
        " ",
        "é",
    ];
    for (search, expected) in searches.iter().zip(cases(misc, "escaped")) {
        assert_eq!(escape_regex_string(search), text(expected));
    }
    let count_inputs = [
        None,
        Some((0.0, 0.0)),
        Some((1.0, 0.0)),
        Some((5.0, 2.0)),
        Some((2.5, 0.5)),
    ];
    for (input, expected) in count_inputs.iter().zip(cases(misc, "countText")) {
        let result = input.map(|(total_count, current_index)| FindResult {
            matches: Vec::new(),
            total_count,
            current_index,
        });
        assert_eq!(get_match_count_text(result.as_ref()), text(expected));
    }
    for (search, expected) in ["", " ", "\t\n", " x ", "　", "﻿"]
        .iter()
        .zip(cases(misc, "emptySearch"))
    {
        assert_eq!(is_empty_search(search), expected.as_bool().expect("bool"));
    }
}

fn match_json(matches: Vec<docx_parse::find_replace::FindMatch>) -> Value {
    Value::Array(
        matches
            .into_iter()
            .map(|found| {
                json!({
                    "paragraphIndex": found.paragraph_index as i64,
                    "contentIndex": found.content_index,
                    "startOffset": found.start_offset,
                    "endOffset": found.end_offset,
                    "text": found.text,
                })
            })
            .collect(),
    )
}

#[test]
fn find_document_parity() {
    let golden = golden();
    for case in cases(&golden, "findParagraph") {
        let got = find_in_paragraph(
            &case["paragraph"],
            text(&case["search"]),
            options(&case["options"]),
            case["paragraphIndex"].as_f64().expect("paragraphIndex"),
        );
        assert_eq!(match_json(got), case["out"], "findParagraph {case}");
    }
    for case in cases(&golden, "findDocument") {
        let got = find_in_document(
            &case["document"],
            text(&case["search"]),
            options(&case["options"]),
        );
        assert_eq!(match_json(got), case["out"], "findDocument {case}");
    }
}

#[test]
fn font_resolver_parity() {
    let golden = golden();
    for case in cases(&golden, "resolveFamily") {
        let got = resolve_font_family(text(&case["name"]));
        assert_eq!(
            json!({
                "googleFont": got.google_font,
                "cssFallback": got.css_fallback,
                "originalFont": got.original_font,
                "hasGoogleEquivalent": got.has_google_equivalent,
                "singleLineRatio": got.single_line_ratio,
            }),
            case["out"],
            "resolveFamily {case}"
        );
    }
    for case in cases(&golden, "hasGoogle") {
        assert_eq!(
            has_google_font_equivalent(text(&case["name"])),
            case["out"].as_bool().expect("bool"),
            "hasGoogle {case}"
        );
    }
    for case in cases(&golden, "googleEquiv") {
        assert_eq!(
            get_google_font_equivalent(text(&case["name"])),
            case["out"].as_str().map(str::to_owned),
            "googleEquiv {case}"
        );
    }
    for case in cases(&golden, "substitute") {
        let got = resolve_word_family_substitute(text(&case["name"])).map(|substitute| {
            json!({ "remote": substitute.remote, "generic": substitute.generic.as_str() })
        });
        assert_eq!(got.unwrap_or(Value::Null), case["out"], "substitute {case}");
    }
    for case in cases(&golden, "googleLoad") {
        assert_eq!(
            get_google_fonts_to_load(&strings(&case["fonts"])),
            strings(&case["out"]),
            "googleLoad {case}"
        );
    }
    for case in cases(&golden, "buildString") {
        let category = match text(&case["category"]) {
            "serif" => FontCategory::Serif,
            "monospace" => FontCategory::Monospace,
            "cursive" => FontCategory::Cursive,
            "fantasy" => FontCategory::Fantasy,
            "system-ui" => FontCategory::SystemUi,
            _ => FontCategory::SansSerif,
        };
        assert_eq!(
            build_font_family_string(&strings(&case["fonts"]), category),
            text(&case["out"]),
            "buildString {case}"
        );
    }
    for case in cases(&golden, "themeFont") {
        let scheme = if case["scheme"].is_null() {
            None
        } else {
            Some(&case["scheme"])
        };
        assert_eq!(
            resolve_theme_font(text(&case["ref"]), scheme),
            case["out"].as_str().map(str::to_owned),
            "themeFont {case}"
        );
    }
}

#[test]
fn font_extractor_parity() {
    let golden = golden();
    for case in cases(&golden, "extract") {
        assert_eq!(
            extract_fonts(&case["doc"]),
            strings(&case["out"]),
            "extract {case}"
        );
    }
    for case in cases(&golden, "summary") {
        let got = get_font_summary(&case["doc"]);
        assert_eq!(
            json!({
                "fonts": got.fonts,
                "themeFonts": got.theme_fonts,
                "styleFonts": got.style_fonts,
                "bodyFonts": got.body_fonts,
            }),
            case["out"],
            "summary {case}"
        );
    }
    for case in cases(&golden, "extractPackage") {
        assert_eq!(
            extract_fonts_from_package(&case["pkg"]),
            strings(&case["out"]),
            "extractPackage {case}"
        );
    }
}
