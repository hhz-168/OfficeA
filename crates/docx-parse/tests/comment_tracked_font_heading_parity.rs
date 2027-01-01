//! Parity against the frozen golden generated from the TS originals
//! before the D7 facade switch; every section is frozen and must not be
//! regenerated from Rust or facade output
//! (`tests/fixtures/generate-comment-tracked-font-heading-golden.ts`).

use docx_parse::comment_utils::{CommentIdAllocator, PENDING_COMMENT_ID, create_comment};
use docx_parse::font_deobfuscation::{deobfuscate_font, is_valid_font_key};
use docx_parse::heading_collector::{HeadingNode, collect_headings};
use docx_parse::tracked_control::{has_tracked_control_content, visit_tracked_control_content};
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!(
        "fixtures/comment-tracked-font-heading-golden.json"
    ))
    .expect("golden json")
}

fn from_bits(value: &Value) -> f64 {
    f64::from_bits(u64::from_str_radix(value.as_str().expect("f64 bits"), 16).expect("f64 bits"))
}

fn bits_eq(actual: f64, expected: &Value, context: &str) {
    let expected = from_bits(expected);
    assert!(
        actual.to_bits() == expected.to_bits() || (actual.is_nan() && expected.is_nan()),
        "{context}: {actual:?} != {expected:?}"
    );
}

fn cases<'a>(value: &'a Value, key: &str) -> &'a Vec<Value> {
    value[key].as_array().expect("array")
}

#[test]
fn comment_allocator_and_factory_parity() {
    let golden = golden();
    bits_eq(
        PENDING_COMMENT_ID,
        &golden["pendingCommentId"],
        "pending id",
    );

    for (i, case) in cases(&golden, "allocator").iter().enumerate() {
        let mut allocator = CommentIdAllocator::new();
        let mut results = Vec::new();
        for op in case["ops"].as_array().expect("ops") {
            match op[0].as_str().expect("op") {
                "next" => results.push(allocator.next_id()),
                "seed" => allocator.seed_above(from_bits(&op[1])),
                other => panic!("unknown op {other}"),
            }
        }
        let expected = case["results"].as_array().expect("results");
        assert_eq!(results.len(), expected.len(), "allocator case {i}");
        for (actual, expected) in results.iter().zip(expected) {
            bits_eq(*actual, expected, &format!("allocator case {i}"));
        }
    }

    for (i, case) in cases(&golden, "commentFactory").iter().enumerate() {
        let mut allocator = CommentIdAllocator::new();
        let seed = case["seed"].as_f64().expect("seed");
        if seed != 0.0 {
            allocator.seed_above(seed);
        }
        let parent_id = if case["parentId"].is_null() {
            None
        } else {
            Some(from_bits(&case["parentId"]))
        };
        let comment = create_comment(
            &mut allocator,
            case["text"].as_str().expect("text"),
            case["author"].as_str().expect("author"),
            parent_id,
            from_bits(&case["epochMs"]),
        )
        .unwrap_or_else(|| panic!("comment case {i}: unexpected invalid date"));
        let expected = &case["expected"];
        bits_eq(comment.id, &expected["id"], &format!("comment case {i} id"));
        assert_eq!(comment.author, expected["author"].as_str().expect("author"));
        assert_eq!(comment.date, expected["date"].as_str().expect("date"));
        assert_eq!(
            comment.parent_id.is_some(),
            expected["hasParent"].as_bool().expect("hasParent"),
            "comment case {i} parent presence"
        );
        if let Some(parent_id) = comment.parent_id {
            bits_eq(
                parent_id,
                &expected["parentId"],
                &format!("comment case {i} parentId"),
            );
        }
        assert_eq!(
            comment.to_json()["content"],
            expected["content"],
            "comment case {i} content"
        );
    }
}

#[test]
fn tracked_control_parity() {
    let golden = golden();
    for (i, case) in cases(&golden, "trackedControl").iter().enumerate() {
        let mut visited = Vec::new();
        visit_tracked_control_content(&case["tree"], false, false, &mut |node| {
            visited.push(node["__id"].as_u64().expect("__id"));
        });
        let expected: Vec<u64> = case["visited"]
            .as_array()
            .expect("visited")
            .iter()
            .map(|id| id.as_u64().expect("id"))
            .collect();
        assert_eq!(visited, expected, "tracked case {i}");
        assert_eq!(
            has_tracked_control_content(&case["tree"]),
            case["has"].as_bool().expect("has"),
            "tracked case {i} has"
        );
    }
}

fn from_hex(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
        .collect()
}

#[test]
fn font_deobfuscation_parity() {
    let golden = golden();
    for (i, case) in cases(&golden, "fontDeobfuscation").iter().enumerate() {
        let key = case["key"].as_str();
        assert_eq!(
            is_valid_font_key(key),
            case["valid"].as_bool().expect("valid"),
            "font case {i} valid"
        );
        let Some(key) = key else {
            continue; // TS throws a TypeError on null/undefined; &str rules it out.
        };
        let data = from_hex(case["data"].as_str().expect("data"));
        match deobfuscate_font(&data, key) {
            Ok(out) => {
                assert!(case["error"].is_null(), "font case {i}: expected error");
                assert_eq!(
                    out,
                    from_hex(case["expected"].as_str().expect("expected")),
                    "font case {i}"
                );
            }
            Err(error) => {
                assert_eq!(
                    error,
                    case["error"].as_str().expect("error"),
                    "font case {i} error"
                );
            }
        }
    }
}

fn heading_node(value: &Value) -> HeadingNode {
    HeadingNode {
        type_name: value["name"].as_str().expect("name").to_owned(),
        outline_level: if value["outlineLevel"].is_null() {
            None
        } else {
            Some(from_bits(&value["outlineLevel"]))
        },
        style_id: value["styleId"].as_str().map(str::to_owned),
        is_text: value["isText"].as_bool().expect("isText"),
        text: value["text"].as_str().map(str::to_owned),
        pos: from_bits(&value["pos"]),
        children: value["children"]
            .as_array()
            .expect("children")
            .iter()
            .map(heading_node)
            .collect(),
    }
}

#[test]
fn heading_collector_parity() {
    let golden = golden();
    for (i, case) in cases(&golden, "headingCollector").iter().enumerate() {
        let headings = collect_headings(&heading_node(&case["doc"]));
        let expected = case["expected"].as_array().expect("expected");
        assert_eq!(headings.len(), expected.len(), "heading case {i} count");
        for (actual, expected) in headings.iter().zip(expected) {
            assert_eq!(
                actual.text,
                expected["text"].as_str().expect("text"),
                "heading case {i} text"
            );
            bits_eq(
                actual.level,
                &expected["level"],
                &format!("heading case {i} level"),
            );
            bits_eq(
                actual.pm_pos,
                &expected["pmPos"],
                &format!("heading case {i} pmPos"),
            );
        }
    }
}
