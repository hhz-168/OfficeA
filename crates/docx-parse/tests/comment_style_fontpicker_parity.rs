//! Parity against golden output generated from the TS originals
//! (`tests/fixtures/generate-comment-style-fontpicker-golden.ts`).

use docx_parse::comment_display::{
    comment_body_text, get_avatar_color, get_comment_semantic_id, get_comment_text,
    get_initials_utf16, get_review_color, get_rich_comment_text, plain_text_from_value,
    truncate_text_utf16,
};
use docx_parse::font_picker::{
    exclude_fonts_by_name, normalize_font_families, select_renderable_fonts,
};
use docx_parse::style_preview::{
    StyleOptionInput, StylePreviewInput, get_style_preview_props, resolve_paragraph_style_options,
};
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!(
        "fixtures/comment-style-fontpicker-golden.json"
    ))
    .expect("golden json")
}

fn from_bits(value: &Value) -> f64 {
    f64::from_bits(u64::from_str_radix(value.as_str().expect("f64 bits"), 16).expect("f64 bits"))
}

fn opt_bits(value: &Value) -> Option<f64> {
    if value.is_null() {
        None
    } else {
        Some(from_bits(value))
    }
}

fn cases<'a>(value: &'a Value, key: &str) -> &'a Vec<Value> {
    value[key].as_array().expect("array")
}

fn units(value: &Value) -> Vec<u16> {
    value
        .as_array()
        .expect("units")
        .iter()
        .map(|unit| unit.as_u64().expect("unit") as u16)
        .collect()
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .expect("strings")
        .iter()
        .map(|item| item.as_str().expect("string").to_owned())
        .collect()
}

#[test]
fn comment_display_parity() {
    let golden = golden();
    for (i, case) in cases(&golden, "commentBody").iter().enumerate() {
        let body = if case["absent"].as_bool().expect("absent") {
            None
        } else {
            Some(&case["body"])
        };
        assert_eq!(
            plain_text_from_value(body),
            case["plain"].as_str().expect("plain"),
            "plain case {i}"
        );
        assert_eq!(
            comment_body_text(body),
            case["commentBody"].as_str().expect("commentBody"),
            "commentBody case {i}"
        );
        assert_eq!(
            get_comment_text(body),
            case["commentText"].as_str().expect("commentText"),
            "commentText case {i}"
        );
    }
    for (i, case) in cases(&golden, "rich").iter().enumerate() {
        let block = if case["blockAbsent"].as_bool().expect("blockAbsent") {
            None
        } else {
            Some(&case["blockContent"])
        };
        assert_eq!(
            get_rich_comment_text(Some(&case["content"]), block),
            case["expected"].as_str().expect("expected"),
            "rich case {i}"
        );
    }
    for (i, case) in cases(&golden, "initials").iter().enumerate() {
        assert_eq!(
            get_initials_utf16(case["name"].as_str().expect("name")),
            units(&case["expected"]),
            "initials case {i}"
        );
    }
    for (i, case) in cases(&golden, "avatar").iter().enumerate() {
        assert_eq!(
            get_avatar_color(case["name"].as_str().expect("name")),
            case["expected"].as_str().expect("expected"),
            "avatar case {i}"
        );
    }
    for (i, case) in cases(&golden, "review").iter().enumerate() {
        assert_eq!(
            get_review_color(
                case["name"].as_str(),
                case["color"].as_str(),
                opt_bits(&case["paletteIndex"]),
            )
            .as_deref(),
            case["expected"].as_str(),
            "review case {i}"
        );
    }
    for (i, case) in cases(&golden, "semantic").iter().enumerate() {
        // NaN/Infinity cannot ride in a JSON number, so non-finite ids
        // are skipped here; String(id) for them is "NaN"/"Infinity",
        // which the semantic-id replace maps letter by letter.
        if let Some(number) = case["id"].get("num")
            && !from_bits(number).is_finite()
        {
            continue;
        }
        let id = if let Some(number) = case["id"].get("num") {
            serde_json::json!(from_bits(number))
        } else {
            case["id"]["str"].clone()
        };
        assert_eq!(
            get_comment_semantic_id(&id),
            case["expected"].as_str().expect("expected"),
            "semantic case {i}"
        );
    }
    for (i, case) in cases(&golden, "truncate").iter().enumerate() {
        let max_length = opt_bits(&case["maxLength"]).unwrap_or(50.0);
        assert_eq!(
            truncate_text_utf16(case["text"].as_str().expect("text"), max_length),
            units(&case["expected"]),
            "truncate case {i}"
        );
    }
}

#[test]
fn style_preview_parity() {
    let golden = golden();
    for (i, case) in cases(&golden, "stylePreview").iter().enumerate() {
        let input = &case["input"];
        let props = get_style_preview_props(&StylePreviewInput {
            style_id: input["styleId"].as_str().expect("styleId").into(),
            font_size: opt_bits(&input["fontSize"]),
            bold: input["bold"].as_bool(),
            italic: input["italic"].as_bool(),
            color: input["color"].as_str().map(str::to_owned),
        });
        let expected = &case["expected"];
        assert_eq!(
            props.font_size,
            expected["fontSize"].as_str().expect("fontSize"),
            "preview case {i} fontSize"
        );
        assert_eq!(
            props.line_height,
            expected["lineHeight"].as_str().expect("lineHeight"),
            "preview case {i} lineHeight"
        );
        assert_eq!(
            props.font_weight,
            expected["fontWeight"].as_str(),
            "preview case {i} fontWeight"
        );
        assert_eq!(
            props.font_style,
            expected["fontStyle"].as_str(),
            "preview case {i} fontStyle"
        );
        assert_eq!(
            props.color.as_deref(),
            expected["color"].as_str(),
            "preview case {i} color"
        );
    }
    for (i, case) in cases(&golden, "resolveStyles").iter().enumerate() {
        let styles: Option<Vec<StyleOptionInput>> = if case["absent"].as_bool().expect("absent") {
            None
        } else {
            Some(
                case["styles"]
                    .as_array()
                    .expect("styles")
                    .iter()
                    .map(|style| StyleOptionInput {
                        style_id: style["styleId"].as_str().expect("styleId").into(),
                        name: style["name"].as_str().map(str::to_owned),
                        style_type: style["type"].as_str().map(str::to_owned),
                        q_format: style["qFormat"].as_bool().unwrap_or(false),
                        hidden: style["hidden"].as_bool().unwrap_or(false),
                        semi_hidden: style["semiHidden"].as_bool().unwrap_or(false),
                        ui_priority: opt_bits(&style["uiPriority"]),
                        r_pr_font_size: opt_bits(&style["rPr"]["fontSize"]),
                        r_pr_bold: style["rPr"]["bold"].as_bool(),
                        r_pr_italic: style["rPr"]["italic"].as_bool(),
                        r_pr_color_rgb: style["rPr"]["colorRgb"].as_str().map(str::to_owned),
                    })
                    .collect(),
            )
        };
        let options = resolve_paragraph_style_options(styles.as_deref());
        let expected = case["expected"].as_array().expect("expected");
        assert_eq!(options.len(), expected.len(), "resolve case {i} len");
        for (option, expected) in options.iter().zip(expected) {
            assert_eq!(
                option.style_id,
                expected["styleId"].as_str().expect("styleId"),
                "resolve case {i}"
            );
            assert_eq!(
                option.name,
                expected["name"].as_str().expect("name"),
                "resolve case {i}"
            );
            let priority = from_bits(&expected["priority"]);
            assert!(
                option.priority.to_bits() == priority.to_bits()
                    || (option.priority.is_nan() && priority.is_nan()),
                "resolve case {i} priority"
            );
            match (option.font_size, opt_bits(&expected["fontSize"])) {
                (None, None) => {}
                (Some(actual), Some(want)) => assert!(
                    actual.to_bits() == want.to_bits() || (actual.is_nan() && want.is_nan()),
                    "resolve case {i} fontSize"
                ),
                other => panic!("resolve case {i} fontSize {other:?}"),
            }
            assert_eq!(option.bold, expected["bold"].as_bool(), "resolve case {i}");
            assert_eq!(
                option.italic,
                expected["italic"].as_bool(),
                "resolve case {i}"
            );
            assert_eq!(
                option.color.as_deref(),
                expected["color"].as_str(),
                "resolve case {i}"
            );
        }
    }
}

#[test]
fn font_picker_parity() {
    let golden = golden();
    for (i, case) in cases(&golden, "selectFonts").iter().enumerate() {
        let renderable = strings(&case["renderable"]);
        let selected = select_renderable_fonts(
            &strings(&case["names"]),
            Some(&strings(&case["embedded"])),
            Some(&strings(&case["exclude"])),
            |name| renderable.iter().any(|candidate| candidate == name),
            |name| format!("css:{name}"),
        );
        let actual: Vec<Value> = selected.iter().map(|font| font.to_json()).collect();
        assert_eq!(Value::Array(actual), case["expected"], "select case {i}");
    }
    for (i, case) in cases(&golden, "excludeFonts").iter().enumerate() {
        let fonts: Option<Vec<Value>> = if case["absent"].as_bool().expect("absent") {
            None
        } else {
            Some(case["fonts"].as_array().expect("fonts").clone())
        };
        assert_eq!(
            Value::Array(exclude_fonts_by_name(
                fonts.as_deref(),
                &strings(&case["existing"])
            )),
            case["expected"],
            "exclude case {i}"
        );
    }
    for (i, case) in cases(&golden, "normalizeFonts").iter().enumerate() {
        let input: Option<Vec<Value>> = if case["absent"].as_bool().expect("absent") {
            None
        } else {
            Some(case["input"].as_array().expect("input").clone())
        };
        let result = normalize_font_families(input.as_deref(), case["dev"].as_bool().expect("dev"));
        match result {
            None => assert!(case["expected"].is_null(), "normalize case {i}"),
            Some((normalized, warnings)) => {
                assert_eq!(
                    Value::Array(normalized),
                    case["expected"],
                    "normalize case {i}"
                );
                assert_eq!(
                    warnings,
                    strings(&case["warnings"]),
                    "normalize case {i} warnings"
                );
            }
        }
    }
}
