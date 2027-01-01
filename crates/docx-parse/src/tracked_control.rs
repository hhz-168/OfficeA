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

// ---------------------------------------------------------------------------
// Resident facade boundary (stage 2-3 D7 follow-up). The paragraph-content
// tree crosses as JSON; the facade stamps each object with `__visitIndex`
// (its identity index) so visited nodes map back to the caller's original
// objects, in visit order, duplicates included. Divergences: non-array
// child fields are childless here where JS would throw iterating them
// (noted at the top of this module); the visited set is computed before
// any callback runs, so a callback mutating the tree mid-visit does not
// affect traversal; cyclic/BigInt-bearing trees throw in the facade's
// JSON.stringify instead of recursing. Plain functions serve the native
// bindings; `pure_*` are the wasm exports.
// ---------------------------------------------------------------------------

pub fn tracked_visit_indices_json(tree_json: &str, control: bool, revision: bool) -> Vec<f64> {
    let Ok(tree) = serde_json::from_str::<Value>(tree_json) else {
        return Vec::new();
    };
    let mut indices = Vec::new();
    visit_tracked_control_content(&tree, control, revision, &mut |node| {
        if let Some(index) = node.get("__visitIndex").and_then(Value::as_f64) {
            indices.push(index);
        }
    });
    indices
}

pub fn tracked_has_json(tree_json: &str) -> bool {
    serde_json::from_str::<Value>(tree_json)
        .map(|tree| has_tracked_control_content(&tree))
        .unwrap_or(false)
}

#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_visit_tracked_control_content(
    tree_json: &str,
    control: bool,
    revision: bool,
) -> Vec<f64> {
    tracked_visit_indices_json(tree_json, control, revision)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_has_tracked_control_content(tree_json: &str) -> bool {
    tracked_has_json(tree_json)
}
