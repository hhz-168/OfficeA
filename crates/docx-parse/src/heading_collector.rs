//! Port of `packages/docx/src/utils/headingCollector.ts` (deprecated legacy
//! walker) over a plain tree mirroring the `EditorTreeNode` contract:
//! `pos` is whatever the caller's `descendants` walk would report.

use crate::color::js_trim;

#[derive(Debug, Clone, Default)]
pub struct HeadingNode {
    pub type_name: String,
    pub outline_level: Option<f64>,
    pub style_id: Option<String>,
    pub is_text: bool,
    pub text: Option<String>,
    pub pos: f64,
    pub children: Vec<HeadingNode>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadingInfo {
    pub text: String,
    pub level: f64,
    pub pm_pos: f64,
}

/// `/^[Hh]eading(\d)$/` then `parseInt(match[1], 10) - 1`.
fn heading_style_level(style_id: &str) -> Option<f64> {
    let bytes = style_id.as_bytes();
    if bytes.len() == 8
        && (bytes[0] == b'H' || bytes[0] == b'h')
        && &bytes[1..7] == b"eading"
        && bytes[7].is_ascii_digit()
    {
        Some(f64::from(bytes[7] - b'0') - 1.0)
    } else {
        None
    }
}

pub fn collect_headings(doc: &HeadingNode) -> Vec<HeadingInfo> {
    let mut headings = Vec::new();
    collect_from(doc, &mut headings);
    headings
}

fn collect_from(node: &HeadingNode, headings: &mut Vec<HeadingInfo>) {
    for child in &node.children {
        if child.type_name == "paragraph" {
            let mut level = child.outline_level;
            if level.is_none() {
                if let Some(style_id) = child.style_id.as_deref().filter(|s| !s.is_empty()) {
                    level = heading_style_level(style_id);
                }
            }
            if let Some(level) = level.filter(|level| (0.0..=8.0).contains(level)) {
                let mut text = String::new();
                for grandchild in &child.children {
                    if grandchild.is_text {
                        if let Some(child_text) = &grandchild.text {
                            text.push_str(child_text);
                        }
                    }
                }
                let trimmed = js_trim(&text);
                if !trimmed.is_empty() {
                    headings.push(HeadingInfo {
                        text: trimmed.to_owned(),
                        level,
                        pm_pos: child.pos,
                    });
                }
            }
        }
        collect_from(child, headings);
    }
}

// ---------------------------------------------------------------------------
// Resident facade boundary (stage 2-3 D7 follow-up). The facade walks the
// `EditorTreeNode` contract (`descendants` for positions, `forEach` for
// children) and sends a plain tree as JSON; outlineLevel/pos cross as f64
// bit patterns so NaN/Infinity/-0 survive, and results return the same
// way. Divergences: lone surrogates in text/styleId cross as U+FFFD; a
// node object shared at several positions reports the first position
// `descendants` gave it; attrs are read for every paragraph up front
// rather than only when the walk reaches it. The plain function serves
// the native bindings; `pure_*` is the wasm export.
// ---------------------------------------------------------------------------

fn heading_node_from_json(value: &serde_json::Value) -> HeadingNode {
    let bits = |key: &str| {
        value
            .get(key)
            .and_then(serde_json::Value::as_str)
            .and_then(|hex| u64::from_str_radix(hex, 16).ok())
            .map(f64::from_bits)
    };
    HeadingNode {
        type_name: value
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        outline_level: bits("outlineLevel"),
        style_id: value
            .get("styleId")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        is_text: value
            .get("isText")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        text: value
            .get("text")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        pos: bits("pos").unwrap_or(0.0),
        children: value
            .get("children")
            .and_then(serde_json::Value::as_array)
            .map(|children| children.iter().map(heading_node_from_json).collect())
            .unwrap_or_default(),
    }
}

pub fn heading_collect_json(tree_json: &str) -> String {
    let headings = serde_json::from_str::<serde_json::Value>(tree_json)
        .map(|tree| collect_headings(&heading_node_from_json(&tree)))
        .unwrap_or_default();
    serde_json::Value::Array(
        headings
            .into_iter()
            .map(|heading| {
                serde_json::json!({
                    "text": heading.text,
                    "level": format!("{:016x}", heading.level.to_bits()),
                    "pmPos": format!("{:016x}", heading.pm_pos.to_bits()),
                })
            })
            .collect(),
    )
    .to_string()
}

#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_collect_headings_json(tree_json: &str) -> String {
    heading_collect_json(tree_json)
}
