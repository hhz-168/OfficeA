//! Port of `packages/docx/src/utils/stylePreview.ts` (pure, no DOM).
//! JS prototype-chain lookups (`STYLE_PREVIEW_SIZES["toString"]`) are
//! not reproduced, matching the earlier batches.

use crate::pure_utils::{js_max, js_min};

#[derive(Debug, Clone, PartialEq)]
pub struct StylePreviewProps {
    pub font_size: String,
    pub line_height: String,
    pub font_weight: Option<&'static str>,
    pub font_style: Option<&'static str>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StylePreviewInput {
    pub style_id: String,
    /// Half-points (OOXML), as in TS.
    pub font_size: Option<f64>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ResolvedStyleOption {
    pub style_id: String,
    pub name: String,
    pub priority: f64,
    pub font_size: Option<f64>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub color: Option<String>,
}

/// The `Style` fields `resolveParagraphStyleOptions` reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StyleOptionInput {
    pub style_id: String,
    pub name: Option<String>,
    pub style_type: Option<String>,
    pub q_format: bool,
    pub hidden: bool,
    pub semi_hidden: bool,
    pub ui_priority: Option<f64>,
    pub r_pr_font_size: Option<f64>,
    pub r_pr_bold: Option<bool>,
    pub r_pr_italic: Option<bool>,
    pub r_pr_color_rgb: Option<String>,
}

pub const HEADING_COLOR: &str = "#4a6c8c";

fn preview_size(style_id: &str) -> Option<f64> {
    Some(match style_id {
        "Title" => 26.0,
        "Subtitle" => 18.0,
        "Heading1" => 24.0,
        "Heading2" => 18.0,
        "Heading3" => 16.0,
        "Heading4" => 14.0,
        "Heading5" | "Heading6" => 13.0,
        "Normal" => 14.0,
        _ => return None,
    })
}

fn default_bold(style_id: &str) -> bool {
    matches!(style_id, "Title" | "Heading1" | "Heading2" | "Heading3")
}

fn default_color(style_id: &str) -> Option<&'static str> {
    (style_id == "Subtitle").then_some("666666")
}

fn js_number(value: f64) -> String {
    let mut buffer = ryu_js::Buffer::new();
    buffer.format(value).into()
}

/// `getStylePreviewProps`. A falsy `font_size` (absent, 0, NaN) falls
/// back to 11 before clamping; `Math.min/max` propagate NaN from a
/// present-but-NaN size only via the truthiness check, so NaN never
/// reaches the clamp. An empty `color` is present for `??` but falsy
/// for the `if`, so the heading default can still apply.
pub fn get_style_preview_props(input: &StylePreviewInput) -> StylePreviewProps {
    let font_size = match preview_size(&input.style_id) {
        Some(known) => format!("{}px", js_number(known)),
        None => {
            let base = match input.font_size {
                Some(size) if size != 0.0 && !size.is_nan() => size / 2.0,
                _ => 11.0,
            };
            format!("{}px", js_number(js_min(js_max(base, 11.0), 20.0)))
        }
    };
    let mut props = StylePreviewProps {
        font_size,
        line_height: "1.3".into(),
        font_weight: None,
        font_style: None,
        color: None,
    };
    if input.bold.unwrap_or_else(|| default_bold(&input.style_id)) {
        props.font_weight = Some("bold");
    }
    if input.italic == Some(true) {
        props.font_style = Some("italic");
    }
    let color = input
        .color
        .as_deref()
        .or_else(|| default_color(&input.style_id));
    if let Some(color) = color.filter(|c| !c.is_empty()) {
        props.color = Some(format!("#{color}"));
    } else if input.style_id.starts_with("Heading") {
        props.color = Some(HEADING_COLOR.into());
    }
    props
}

/// `resolveParagraphStyleOptions`: visible paragraph styles sorted by UI
/// priority. JS sort is stable and a NaN comparator result counts as 0;
/// both are preserved. An empty `name` falls back to the style id (`||`).
pub fn resolve_paragraph_style_options(
    styles: Option<&[StyleOptionInput]>,
) -> Vec<ResolvedStyleOption> {
    let Some(styles) = styles.filter(|styles| !styles.is_empty()) else {
        return Vec::new();
    };
    let mut options: Vec<ResolvedStyleOption> = styles
        .iter()
        .filter(|style| style.style_type.as_deref() == Some("paragraph"))
        .filter(|style| style.q_format || !(style.hidden || style.semi_hidden))
        .map(|style| ResolvedStyleOption {
            style_id: style.style_id.clone(),
            name: style
                .name
                .clone()
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| style.style_id.clone()),
            priority: style.ui_priority.unwrap_or(99.0),
            font_size: style.r_pr_font_size,
            bold: style.r_pr_bold,
            italic: style.r_pr_italic,
            color: style.r_pr_color_rgb.clone(),
        })
        .collect();
    options.sort_by(|a, b| {
        let diff = a.priority - b.priority;
        if diff.is_nan() {
            std::cmp::Ordering::Equal
        } else {
            diff.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
        }
    });
    options
}
