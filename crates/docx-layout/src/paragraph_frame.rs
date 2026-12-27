//! Positioned paragraph text frames (`w:framePr`).

use crate::types::{LayoutBlock, ParagraphBlock, ParagraphFrame};

/// The frame placing `block` out of flow, when it declares a width and a
/// position on both axes. Frames missing either keep flowing, as do
/// `wrap="none"` and inline-aligned frames.
pub(crate) fn positioned_frame(block: &LayoutBlock) -> Option<&ParagraphFrame> {
    let LayoutBlock::Paragraph(paragraph) = block else {
        return None;
    };
    paragraph_frame(paragraph)
}

pub(crate) fn paragraph_frame(paragraph: &ParagraphBlock) -> Option<&ParagraphFrame> {
    let frame = paragraph.attrs.as_ref()?.frame.as_ref()?;
    let width = frame
        .width
        .filter(|width| width.is_finite() && *width > 0.0)?;
    let _ = width;
    if matches!(frame.wrap.as_deref(), Some("none"))
        || matches!(frame.x_align.as_deref(), Some("inline"))
        || matches!(frame.y_align.as_deref(), Some("inline"))
        || (frame.x.is_none() && frame.x_align.is_none())
        || (frame.y.is_none() && frame.y_align.is_none())
    {
        return None;
    }
    Some(frame)
}

/// Whether two frames are the same frame for stacking: anchor defaults
/// (`page` horizontally, `margin` vertically) fill in absent anchors, so a
/// paragraph spelling them out still continues the group.
pub(crate) fn same_frame(left: &ParagraphFrame, right: &ParagraphFrame) -> bool {
    left.width == right.width
        && left.height == right.height
        && left.h_anchor.as_deref().unwrap_or("page") == right.h_anchor.as_deref().unwrap_or("page")
        && left.v_anchor.as_deref().unwrap_or("margin")
            == right.v_anchor.as_deref().unwrap_or("margin")
        && left.x == right.x
        && left.y == right.y
        && left.x_align == right.x_align
        && left.y_align == right.y_align
        && left.wrap == right.wrap
}

/// Page geometry a frame resolves against, in layout pixels.
pub(crate) struct FramePage {
    pub page_width: f64,
    pub page_height: f64,
    pub margin_left: f64,
    pub margin_right: f64,
    pub margin_top: f64,
    pub margin_bottom: f64,
}

/// The frame's page-coordinate origin for a group `group_height` tall.
pub(crate) fn frame_origin(
    frame: &ParagraphFrame,
    page: &FramePage,
    group_height: f64,
) -> (f64, f64) {
    let width = frame.width.unwrap_or(0.0);
    let (x_start, x_end) = match frame.h_anchor.as_deref() {
        Some("margin" | "text") => (page.margin_left, page.page_width - page.margin_right),
        _ => (0.0, page.page_width),
    };
    let x = if let Some(offset) = frame.x {
        x_start + offset
    } else {
        match frame.x_align.as_deref() {
            Some("center") => x_start + (x_end - x_start - width) / 2.0,
            Some("right" | "outside") => x_end - width,
            _ => x_start,
        }
    };
    let (y_start, y_end) = match frame.v_anchor.as_deref() {
        Some("page") => (0.0, page.page_height),
        _ => (page.margin_top, page.page_height - page.margin_bottom),
    };
    let y = if let Some(offset) = frame.y {
        y_start + offset
    } else {
        match frame.y_align.as_deref() {
            Some("center") => y_start + (y_end - y_start - group_height) / 2.0,
            Some("bottom") => y_end - group_height,
            _ => y_start,
        }
    };
    (x, y)
}

/// The wrap exclusion a frame group casts over the body column, as
/// `(left_margin, right_margin, top_y, bottom_y, full_width)` with `top_y`
/// relative to the content top. `None` when the frame misses the column or
/// text does not wrap around it.
pub(crate) fn frame_zone(
    frame: &ParagraphFrame,
    page: &FramePage,
    content_width: f64,
    group_height: f64,
) -> Option<(f64, f64, f64, f64, bool)> {
    if !matches!(
        frame.wrap.as_deref(),
        None | Some("around" | "auto" | "notBeside")
    ) {
        return None;
    }
    let (x, y) = frame_origin(frame, page, group_height);
    let width = frame.width.unwrap_or(0.0);
    let left = x - page.margin_left;
    let right = left + width;
    if right <= 0.0 || left >= content_width {
        return None;
    }
    let top_y = y - page.margin_top;
    let bottom_y = top_y + group_height;
    if frame.wrap.as_deref() == Some("notBeside") || (left <= 0.0 && right >= content_width) {
        return Some((0.0, 0.0, top_y, bottom_y, true));
    }
    if left + width / 2.0 < content_width / 2.0 {
        Some((right.max(0.0), 0.0, top_y, bottom_y, false))
    } else {
        Some((0.0, (content_width - left).max(0.0), top_y, bottom_y, false))
    }
}
