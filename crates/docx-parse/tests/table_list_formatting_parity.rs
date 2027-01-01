//! Parity against golden output generated from the TS originals
//! (`tests/fixtures/generate-table-list-formatting-golden.ts`). Every
//! section is frozen (the TS originals were deleted or replaced by
//! Rust-backed shims in the D7 follow-ups) and must not be regenerated
//! from Rust or the facades.

use docx_parse::formatting_merge::{
    merge_paragraph_formatting, merge_style_run_formatting, merge_text_formatting,
};
use docx_parse::list_state::*;
use docx_parse::table_split::*;
use serde_json::{Map, Value};

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/table-list-formatting-golden.json"))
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

fn widths(value: &Value) -> Vec<f64> {
    value
        .as_array()
        .expect("widths")
        .iter()
        .map(from_bits)
        .collect()
}

fn anchor(value: &Value) -> CellAnchor<String> {
    let fields = value.as_array().expect("anchor");
    CellAnchor {
        data: fields[0].as_str().expect("data").to_owned(),
        row: fields[1].as_f64().expect("row"),
        col: fields[2].as_f64().expect("col"),
        rowspan: fields[3].as_f64().expect("rowspan"),
        colspan: fields[4].as_f64().expect("colspan"),
    }
}

#[test]
fn table_split_parity() {
    let golden = golden();

    for (i, case) in cases(&golden, "sumColumnWidths").iter().enumerate() {
        let actual = sum_column_widths(
            &widths(&case["widths"]),
            from_bits(&case["start"]),
            from_bits(&case["span"]),
        );
        bits_eq(actual, &case["expected"], &format!("sumColumnWidths[{i}]"));
    }

    for (i, case) in cases(&golden, "redistributeColumnWidths")
        .iter()
        .enumerate()
    {
        let actual = redistribute_column_widths(
            &widths(&case["widths"]),
            from_bits(&case["startCol"]),
            from_bits(&case["currentSpan"]),
            from_bits(&case["targetSpan"]),
        );
        let expected = widths(&case["expected"]);
        assert_eq!(actual.len(), expected.len(), "redistribute[{i}] length");
        for (j, (a, e)) in actual.iter().zip(&expected).enumerate() {
            assert!(
                a.to_bits() == e.to_bits() || (a.is_nan() && e.is_nan()),
                "redistribute[{i}][{j}]: {a:?} != {e:?}"
            );
        }
    }

    for (i, case) in cases(&golden, "computeSplitLayout").iter().enumerate() {
        let anchors: Vec<_> = case["anchors"]
            .as_array()
            .expect("anchors")
            .iter()
            .map(anchor)
            .collect();
        let target = anchor(&case["target"]);
        let target_index = case["targetIndex"].as_i64().expect("targetIndex");
        let result = compute_split_layout(
            &anchors,
            usize::try_from(target_index).ok(),
            &target,
            case["rows"].as_f64().expect("rows"),
            case["cols"].as_f64().expect("cols"),
            case["totalRows"].as_f64().expect("totalRows"),
            |is_original, r, c| format!("new-{is_original}-{r}-{c}"),
        );
        let expected = &case["expected"];
        let expected_anchors = expected["anchors"].as_array().expect("expected anchors");
        assert_eq!(
            result.anchors.len(),
            expected_anchors.len(),
            "layout[{i}] anchor count"
        );
        for (j, (actual, exp)) in result.anchors.iter().zip(expected_anchors).enumerate() {
            let exp = exp.as_array().expect("expected anchor");
            assert_eq!(
                actual.data,
                exp[0].as_str().expect("data"),
                "layout[{i}][{j}] data"
            );
            bits_eq(actual.row, &exp[1], &format!("layout[{i}][{j}] row"));
            bits_eq(actual.col, &exp[2], &format!("layout[{i}][{j}] col"));
            bits_eq(
                actual.rowspan,
                &exp[3],
                &format!("layout[{i}][{j}] rowspan"),
            );
            bits_eq(
                actual.colspan,
                &exp[4],
                &format!("layout[{i}][{j}] colspan"),
            );
        }
        bits_eq(
            result.delta_rows,
            &expected["deltaRows"],
            &format!("layout[{i}] deltaRows"),
        );
        bits_eq(
            result.delta_cols,
            &expected["deltaCols"],
            &format!("layout[{i}] deltaCols"),
        );
        bits_eq(
            result.new_row_count,
            &expected["newRowCount"],
            &format!("layout[{i}] newRowCount"),
        );
    }

    for (i, case) in cases(&golden, "buildAnchorMaps").iter().enumerate() {
        let anchors: Vec<_> = case["anchors"]
            .as_array()
            .expect("anchors")
            .iter()
            .map(anchor)
            .collect();
        let (by_start, by_covered) = build_anchor_maps(&anchors);
        for (name, map) in [("byStart", &by_start), ("byCoveredSlot", &by_covered)] {
            let expected: Vec<(String, usize)> = case[name]
                .as_array()
                .expect("entries")
                .iter()
                .map(|entry| {
                    let entry = entry.as_array().expect("entry");
                    (
                        entry[0].as_str().expect("key").to_owned(),
                        entry[1].as_u64().expect("index") as usize,
                    )
                })
                .collect();
            assert_eq!(map.entries(), expected.as_slice(), "maps[{i}] {name}");
        }
    }

    for (i, case) in cases(&golden, "computeSplitDialogDefaults")
        .iter()
        .enumerate()
    {
        let actual =
            compute_split_dialog_defaults(from_bits(&case["rowspan"]), from_bits(&case["colspan"]));
        let expected = case["expected"].as_array().expect("expected");
        bits_eq(
            actual.min_rows,
            &expected[0],
            &format!("dialog[{i}] minRows"),
        );
        bits_eq(
            actual.min_cols,
            &expected[1],
            &format!("dialog[{i}] minCols"),
        );
        bits_eq(
            actual.initial_rows,
            &expected[2],
            &format!("dialog[{i}] initialRows"),
        );
        bits_eq(
            actual.initial_cols,
            &expected[3],
            &format!("dialog[{i}] initialCols"),
        );
    }
}

fn list_state(value: &Value) -> Option<ListState> {
    if value.is_null() {
        return None;
    }
    Some(ListState {
        list_type: match value["type"].as_str().expect("type") {
            "bullet" => ListType::Bullet,
            "numbered" => ListType::Numbered,
            _ => ListType::None,
        },
        level: from_bits(&value["level"]),
        is_in_list: value["isInList"].as_bool().expect("isInList"),
        num_id: if value["numId"].is_null() {
            None
        } else {
            Some(from_bits(&value["numId"]))
        },
    })
}

fn assert_state(actual: &ListState, expected: &Value, context: &str) {
    let expected = list_state(expected).expect("expected state");
    assert_eq!(actual.list_type, expected.list_type, "{context} type");
    assert_eq!(actual.is_in_list, expected.is_in_list, "{context} isInList");
    assert!(
        actual.level.to_bits() == expected.level.to_bits()
            || (actual.level.is_nan() && expected.level.is_nan()),
        "{context} level: {:?} != {:?}",
        actual.level,
        expected.level
    );
    match (actual.num_id, expected.num_id) {
        (None, None) => {}
        (Some(a), Some(e)) => assert!(
            a.to_bits() == e.to_bits() || (a.is_nan() && e.is_nan()),
            "{context} numId: {a:?} != {e:?}"
        ),
        other => panic!("{context} numId: {other:?}"),
    }
}

#[test]
fn list_state_parity() {
    let golden = golden();

    assert_state(
        &create_default_list_state(),
        &serde_json::json!({"type": "none", "level": "0000000000000000", "isInList": false, "numId": null}),
        "default",
    );

    for (i, case) in cases(&golden, "listCreate").iter().enumerate() {
        let level = from_bits(&case["level"]);
        let num_id = if case["numId"].is_null() {
            None
        } else {
            Some(from_bits(&case["numId"]))
        };
        assert_state(
            &create_bullet_list_state(level, num_id),
            &case["bullet"],
            &format!("createBullet[{i}]"),
        );
        assert_state(
            &create_numbered_list_state(level, num_id),
            &case["numbered"],
            &format!("createNumbered[{i}]"),
        );
    }

    for (i, case) in cases(&golden, "listPredicates").iter().enumerate() {
        let state = list_state(&case["state"]);
        assert_eq!(
            is_bullet_list_state(state.as_ref()),
            case["bullet"].as_bool().expect("bullet"),
            "predicates[{i}] bullet"
        );
        assert_eq!(
            is_numbered_list_state(state.as_ref()),
            case["numbered"].as_bool().expect("numbered"),
            "predicates[{i}] numbered"
        );
        assert_eq!(
            is_any_list_state(state.as_ref()),
            case["any"].as_bool().expect("any"),
            "predicates[{i}] any"
        );
    }

    for (i, case) in cases(&golden, "listIndent").iter().enumerate() {
        let level = from_bits(&case["level"]);
        bits_eq(
            get_next_indent_level(level),
            &case["next"],
            &format!("indent[{i}] next"),
        );
        bits_eq(
            get_previous_indent_level(level),
            &case["previous"],
            &format!("indent[{i}] previous"),
        );
    }

    for (i, case) in cases(&golden, "listToggle").iter().enumerate() {
        let state = list_state(&case["state"]);
        let target = match case["targetType"].as_str().expect("targetType") {
            "bullet" => ListType::Bullet,
            "numbered" => ListType::Numbered,
            _ => ListType::None,
        };
        assert_state(
            &toggle_list_type(state.as_ref(), target),
            &case["expected"],
            &format!("toggle[{i}]"),
        );
    }
}

fn record(value: &Value) -> Option<Map<String, Value>> {
    value.as_object().cloned()
}

fn assert_merge(actual: Option<Map<String, Value>>, expected: &Value, context: &str) {
    let actual = actual.map(Value::Object).unwrap_or(Value::Null);
    assert_eq!(&actual, expected, "{context}");
}

#[test]
fn formatting_merge_parity() {
    let golden = golden();

    for (i, case) in cases(&golden, "mergeTextFormatting").iter().enumerate() {
        let target = record(&case["target"]);
        let source = record(&case["source"]);
        assert_merge(
            merge_text_formatting(target.as_ref(), source.as_ref()),
            &case["expected"],
            &format!(
                "mergeTextFormatting[{i}] target={} source={}",
                case["target"], case["source"]
            ),
        );
    }

    for (i, case) in cases(&golden, "mergeStyleRunFormatting").iter().enumerate() {
        let target = record(&case["target"]);
        let source = record(&case["source"]);
        assert_merge(
            merge_style_run_formatting(target.as_ref(), source.as_ref()),
            &case["expected"],
            &format!(
                "mergeStyleRunFormatting[{i}] target={} source={}",
                case["target"], case["source"]
            ),
        );
    }

    for (i, case) in cases(&golden, "mergeParagraphFormatting")
        .iter()
        .enumerate()
    {
        let target = record(&case["target"]);
        let source = record(&case["source"]);
        assert_merge(
            merge_paragraph_formatting(target.as_ref(), source.as_ref()),
            &case["expected"],
            &format!(
                "mergeParagraphFormatting[{i}] target={} source={}",
                case["target"], case["source"]
            ),
        );
    }
}
