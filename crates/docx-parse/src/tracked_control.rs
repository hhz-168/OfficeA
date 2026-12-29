//! Port of `packages/docx/src/utils/trackedControlContent.ts` over the
//! open-record paragraph-content model (`serde_json::Value`), like
//! `formatting_merge`. Non-array child fields are treated as childless;
//! JS would throw iterating a non-iterable there.

use serde_json::Value;

fn node_type(node: &Value) -> Option<&str> {
    node.get("type").and_then(Value::as_str)
}

fn children<'a>(node: &'a Value, key: &str) -> &'a [Value] {
    node.get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// `structured?.inline ?? fallback`: a present non-null `inline` wins, even
/// when empty; `null`/absent at either level falls back.
fn structured_inline<'a>(node: &'a Value, key: &str, fallback: &str) -> &'a [Value] {
    match node
        .get(key)
        .and_then(|structured| structured.get("inline"))
    {
        Some(inline) if !inline.is_null() => inline.as_array().map_or(&[], Vec::as_slice),
        _ => children(node, fallback),
    }
}

pub fn visit_tracked_control_content(
    node: &Value,
    control: bool,
    revision: bool,
    visit: &mut dyn FnMut(&Value),
) {
    let kind = node_type(node);
    let control = control || kind == Some("inlineSdt");
    let revision =
        revision || matches!(kind, Some("insertion" | "deletion" | "moveFrom" | "moveTo"));
    if control && revision {
        visit(node);
    }
    let recurse = |child: &Value, visit: &mut dyn FnMut(&Value)| {
        if node_type(child) == Some("run") && !(control && revision) {
            return;
        }
        visit_tracked_control_content(child, control, revision, visit);
    };
    let kids: &[Value] = match kind {
        Some("inlineSdt" | "insertion" | "deletion" | "moveFrom" | "moveTo") => {
            children(node, "content")
        }
        Some("hyperlink") => match node.get("structuredChildren") {
            Some(structured) if !structured.is_null() => {
                structured.as_array().map_or(&[], Vec::as_slice)
            }
            _ => children(node, "children"),
        },
        Some("simpleField") => structured_inline(node, "structuredResult", "content"),
        Some("complexField") => {
            for child in structured_inline(node, "structuredCode", "fieldCode") {
                recurse(child, visit);
            }
            structured_inline(node, "structuredResult", "fieldResult")
        }
        _ => return,
    };
    for child in kids {
        recurse(child, visit);
    }
}

pub fn has_tracked_control_content(node: &Value) -> bool {
    let mut found = false;
    visit_tracked_control_content(node, false, false, &mut |_| found = true);
    found
}
