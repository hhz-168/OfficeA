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
