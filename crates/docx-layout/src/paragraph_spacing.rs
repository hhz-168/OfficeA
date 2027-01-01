//! Paragraph spacing resolution.

use crate::display_list::border_paints;
use crate::types::{
    BorderStyle, LayoutBlock, MeasuredBlock, ParagraphBlock, ParagraphBorders, Run, ShapeBlock,
};

/// Resolve paragraph line units against the section pitch.
pub fn resolve_line_unit_spacing(block: &mut LayoutBlock, line_px: f64) {
    match block {
        LayoutBlock::Paragraph(paragraph) => resolve_paragraph_line_spacing(paragraph, line_px),
        LayoutBlock::Table(table) => {
            for row in &mut table.rows {
                for cell in &mut row.cells {
                    for block in &mut cell.blocks {
                        resolve_line_unit_spacing(block, line_px);
                    }
                }
            }
        }
        LayoutBlock::TextBox(text_box) => {
            for paragraph in &mut text_box.content {
                resolve_paragraph_line_spacing(paragraph, line_px);
            }
        }
        LayoutBlock::Shape(shape) => resolve_shape_line_spacing(shape, line_px),
        _ => {}
    }
}

fn resolve_shape_line_spacing(shape: &mut ShapeBlock, line_px: f64) {
    if let Some(paragraphs) = &mut shape.inner_text {
        for paragraph in paragraphs {
            resolve_paragraph_line_spacing(paragraph, line_px);
        }
    }
    for child in &mut shape.children {
        resolve_shape_line_spacing(child, line_px);
    }
}

fn resolve_paragraph_line_spacing(paragraph: &mut ParagraphBlock, line_px: f64) {
    for run in &mut paragraph.runs {
        if let Run::Image(image) = run
            && let Some(shape) = &mut image.inline_shape
        {
            resolve_shape_line_spacing(shape, line_px);
        }
    }
    let Some(spacing) = paragraph
        .attrs
        .as_mut()
        .and_then(|attrs| attrs.spacing.as_mut())
    else {
        return;
    };
    if let Some(lines) = spacing
        .before_lines
        .filter(|lines| lines.is_finite() && *lines > 0.0)
    {
        spacing.before = Some(lines * line_px / 100.0);
    }
    if let Some(lines) = spacing
        .after_lines
        .filter(|lines| lines.is_finite() && *lines > 0.0)
    {
        spacing.after = Some(lines * line_px / 100.0);
    }
}

/// Resolve the section's document-grid snap pitch onto every paragraph in
/// the block tree (recursing into tables, text boxes and shapes, mirroring
/// [`resolve_line_unit_spacing`]). `None` clears any pitch, so sections
/// without an activating grid measure exactly as before.
pub fn resolve_doc_grid_pitch(block: &mut LayoutBlock, pitch_px: Option<f64>) {
    match block {
        LayoutBlock::Paragraph(paragraph) => resolve_paragraph_doc_grid_pitch(paragraph, pitch_px),
        LayoutBlock::Table(table) => {
            for row in &mut table.rows {
                for cell in &mut row.cells {
                    for block in &mut cell.blocks {
                        resolve_doc_grid_pitch(block, pitch_px);
                    }
                }
            }
        }
        LayoutBlock::TextBox(text_box) => {
            for paragraph in &mut text_box.content {
                resolve_paragraph_doc_grid_pitch(paragraph, pitch_px);
            }
        }
        LayoutBlock::Shape(shape) => resolve_shape_doc_grid_pitch(shape, pitch_px),
        _ => {}
    }
}

fn resolve_shape_doc_grid_pitch(shape: &mut ShapeBlock, pitch_px: Option<f64>) {
    if let Some(paragraphs) = &mut shape.inner_text {
        for paragraph in paragraphs {
            resolve_paragraph_doc_grid_pitch(paragraph, pitch_px);
        }
    }
    for child in &mut shape.children {
        resolve_shape_doc_grid_pitch(child, pitch_px);
    }
}

fn resolve_paragraph_doc_grid_pitch(paragraph: &mut ParagraphBlock, pitch_px: Option<f64>) {
    if let Some(attrs) = paragraph.attrs.as_mut() {
        attrs.doc_grid_pitch_px = pitch_px;
    } else if pitch_px.is_some() {
        paragraph.attrs = Some(crate::types::ParagraphAttrs {
            doc_grid_pitch_px: pitch_px,
            ..crate::types::ParagraphAttrs::default()
        });
    }
    for run in &mut paragraph.runs {
        if let Run::Image(image) = run
            && let Some(shape) = &mut image.inline_shape
        {
            resolve_shape_doc_grid_pitch(shape, pitch_px);
        }
    }
}

pub(crate) fn is_empty_paragraph(block: &ParagraphBlock) -> bool {
    if block.runs.is_empty() {
        return true;
    }
    if block.runs.len() != 1 {
        return false;
    }
    match &block.runs[0] {
        Run::Text(r) => r.text.is_empty(),
        _ => false,
    }
}

/// The layout room a painted paragraph border edge takes beyond the text:
/// its `w:space` gap plus its stroke width.
pub(crate) fn border_extent(edge: Option<&BorderStyle>) -> f64 {
    edge.filter(|edge| border_paints(edge.style.as_deref(), None, edge.width))
        .map_or(0.0, |edge| {
            let extent = edge.space.unwrap_or(0.0).max(0.0) + edge.width.unwrap_or(1.0).max(0.0);
            if extent.is_finite() { extent } else { 0.0 }
        })
}

fn paragraph_borders(block: &ParagraphBlock) -> Option<&ParagraphBorders> {
    block.attrs.as_ref()?.borders.as_ref()
}

/// Word fits a border edge inside the paragraph's own spacing when that
/// spacing already covers the edge's room, and only stretches the spacing
/// to the room when it does not.
fn spacing_covering_border(spacing: f64, edge: Option<&BorderStyle>) -> f64 {
    let extent = border_extent(edge);
    if extent > 0.0 {
        spacing.max(extent)
    } else {
        spacing
    }
}

/// Returns effective leading spacing, covering the top border's room.
pub fn get_spacing_before(block: &ParagraphBlock) -> f64 {
    let before = block
        .attrs
        .as_ref()
        .and_then(|a| a.spacing.as_ref())
        .and_then(|s| s.before)
        .unwrap_or(0.0);
    spacing_covering_border(
        before,
        paragraph_borders(block).and_then(|borders| borders.top.as_ref()),
    )
}

/// Leading spacing split into the collapsible authored spacing and the
/// border excess: the top border's room beyond that spacing. Word absorbs
/// the border room into the paragraph's own spacing only; a neighbour's
/// spacing does not absorb it, so the excess always adds to the gap.
pub fn spacing_before_parts(block: &ParagraphBlock) -> (f64, f64) {
    let before = block
        .attrs
        .as_ref()
        .and_then(|a| a.spacing.as_ref())
        .and_then(|s| s.before)
        .unwrap_or(0.0);
    let extent = border_extent(paragraph_borders(block).and_then(|b| b.top.as_ref()));
    (before, (extent - before).max(0.0))
}

/// Trailing counterpart of [`spacing_before_parts`].
pub fn spacing_after_parts(block: &ParagraphBlock) -> (f64, f64) {
    let after = block
        .attrs
        .as_ref()
        .and_then(|a| a.spacing.as_ref())
        .and_then(|s| s.after)
        .unwrap_or(0.0);
    let extent = border_extent(paragraph_borders(block).and_then(|b| b.bottom.as_ref()));
    (after, (extent - after).max(0.0))
}

/// Returns effective trailing spacing, covering the bottom border's room.
pub fn get_spacing_after(block: &ParagraphBlock) -> f64 {
    let after = block
        .attrs
        .as_ref()
        .and_then(|a| a.spacing.as_ref())
        .and_then(|s| s.after)
        .unwrap_or(0.0);
    spacing_covering_border(
        after,
        paragraph_borders(block).and_then(|borders| borders.bottom.as_ref()),
    )
}

fn border_edges_form_group(a: Option<&BorderStyle>, b: Option<&BorderStyle>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.style == b.style && a.width == b.width && a.color == b.color,
        _ => false,
    }
}

/// Whether two adjacent paragraphs form one border group (§17.3.1.24):
/// only the group's outer edges paint and take room, the interior edges
/// are replaced by the `between` rule.
fn borders_form_group(a: &ParagraphBlock, b: &ParagraphBlock) -> bool {
    let (Some(a), Some(b)) = (paragraph_borders(a), paragraph_borders(b)) else {
        return false;
    };
    border_edges_form_group(a.top.as_ref(), b.top.as_ref())
        && border_edges_form_group(a.bottom.as_ref(), b.bottom.as_ref())
        && border_edges_form_group(a.left.as_ref(), b.left.as_ref())
        && border_edges_form_group(a.right.as_ref(), b.right.as_ref())
        && border_edges_form_group(a.between.as_ref(), b.between.as_ref())
}

fn effective_style_id(block: &ParagraphBlock) -> &str {
    let attrs = block.attrs.as_ref();
    attrs
        .and_then(|attrs| {
            attrs
                .effective_style_id
                .as_deref()
                .filter(|style| !style.is_empty())
        })
        .or_else(|| {
            attrs.and_then(|attrs| attrs.style_id.as_deref().filter(|style| !style.is_empty()))
        })
        .unwrap_or("")
}

fn effective_num_id(block: &ParagraphBlock) -> Option<f64> {
    block
        .attrs
        .as_ref()?
        .num_pr
        .as_ref()?
        .num_id
        .filter(|id| id.is_finite() && *id > 0.0)
}

pub fn suppress_document_auto_before(block: &mut LayoutBlock) {
    if let LayoutBlock::Paragraph(paragraph) = block
        && let Some(spacing) = paragraph
            .attrs
            .as_mut()
            .and_then(|attrs| attrs.spacing.as_mut())
        && spacing.before_auto == Some(true)
    {
        spacing.before = Some(0.0);
    }
}

pub fn suppress_break_auto_before(block: &mut LayoutBlock, previous: Option<&LayoutBlock>) {
    let LayoutBlock::Paragraph(paragraph) = block else {
        return;
    };
    let breaks_before = paragraph.attrs.as_ref().is_some_and(|attrs| {
        attrs.page_break_before == Some(true) || attrs.page_break_before_run == Some(true)
    }) || matches!(previous, Some(LayoutBlock::PageBreak(_)));
    if !breaks_before {
        return;
    }
    if let Some(spacing) = paragraph
        .attrs
        .as_mut()
        .and_then(|attrs| attrs.spacing.as_mut())
        && spacing.before_auto == Some(true)
    {
        spacing.before = Some(0.0);
    }
}

pub fn suppress_list_auto_spacing(
    block: &mut LayoutBlock,
    previous: Option<&LayoutBlock>,
    next: Option<&LayoutBlock>,
) {
    let LayoutBlock::Paragraph(paragraph) = block else {
        return;
    };
    let Some(num_id) = effective_num_id(paragraph) else {
        return;
    };
    let same_list = |neighbor: Option<&LayoutBlock>| {
        matches!(neighbor, Some(LayoutBlock::Paragraph(other))
            if effective_num_id(other) == Some(num_id))
    };
    let Some(spacing) = paragraph
        .attrs
        .as_mut()
        .and_then(|attrs| attrs.spacing.as_mut())
    else {
        return;
    };
    if spacing.before_auto == Some(true) && same_list(previous) {
        spacing.before = Some(0.0);
    }
    if spacing.after_auto == Some(true) && same_list(next) {
        spacing.after = Some(0.0);
    }
}

/// The indices of the blocks that take part in the text flow; anchored
/// drawings are lowered ahead of their paragraph and sit outside it.
fn flow_indices<T>(items: &[T], block: impl Fn(&T) -> &LayoutBlock) -> Vec<usize> {
    (0..items.len())
        .filter(|&index| crate::header_footer::contributes_to_flow(block(&items[index])))
        .collect()
}

/// Splits `items` into the flow neighbours of `flow[k]` and the item itself.
fn flow_window<'a, T>(
    items: &'a mut [T],
    flow: &[usize],
    k: usize,
) -> (Option<&'a T>, &'a mut T, Option<&'a T>) {
    let index = flow[k];
    let (head, tail) = items.split_at_mut(index);
    let (current, rest) = tail.split_first_mut().unwrap();
    let previous = k.checked_sub(1).map(|j| &head[flow[j]]);
    let next = flow.get(k + 1).map(|&n| &rest[n - index - 1]);
    (previous, current, next)
}

pub fn apply_list_auto_spacing_blocks(blocks: &mut [LayoutBlock]) {
    let flow = flow_indices(blocks, |block| block);
    for k in 0..flow.len() {
        let (previous, current, next) = flow_window(blocks, &flow, k);
        suppress_list_auto_spacing(current, previous, next);
    }
    for block in blocks.iter_mut() {
        if let LayoutBlock::Table(table) = block {
            for row in &mut table.rows {
                for cell in &mut row.cells {
                    apply_list_auto_spacing_blocks(&mut cell.blocks);
                }
            }
        }
    }
}

pub(crate) fn contextual_spacing_suppression(
    previous: &ParagraphBlock,
    next: &ParagraphBlock,
) -> (bool, bool) {
    if effective_style_id(previous) != effective_style_id(next) {
        return (false, false);
    }
    let contextual = |paragraph: &ParagraphBlock| {
        paragraph
            .attrs
            .as_ref()
            .is_some_and(|attrs| attrs.contextual_spacing == Some(true))
    };
    (contextual(previous), contextual(next))
}

pub(crate) fn contextual_spacing_pair(curr: &mut LayoutBlock, next: &mut LayoutBlock) {
    let LayoutBlock::Paragraph(c) = curr else {
        return;
    };
    let next_is_table = matches!(next, LayoutBlock::Table(_));
    let n = match next {
        LayoutBlock::Paragraph(paragraph) => paragraph,
        LayoutBlock::Table(table) if table.floating.is_none() && is_empty_paragraph(c) => {
            let Some(LayoutBlock::Paragraph(paragraph)) = table
                .rows
                .first_mut()
                .and_then(|row| row.cells.first_mut())
                .and_then(|cell| cell.blocks.first_mut())
            else {
                return;
            };
            paragraph
        }
        _ => return,
    };
    let (suppress_after, suppress_before) = contextual_spacing_suppression(c, n);
    if suppress_after
        && let Some(spacing) = c.attrs.as_mut().and_then(|attrs| attrs.spacing.as_mut())
    {
        spacing.after = Some(0.0);
    }
    if !next_is_table
        && suppress_before
        && let Some(spacing) = n.attrs.as_mut().and_then(|attrs| attrs.spacing.as_mut())
    {
        spacing.before = Some(0.0);
    }
}

pub fn apply_contextual_spacing_blocks(blocks: &mut [LayoutBlock]) {
    apply_list_auto_spacing_blocks(blocks);
    for i in 0..blocks.len().saturating_sub(1) {
        let (head, tail) = blocks.split_at_mut(i + 1);
        contextual_spacing_pair(&mut head[i], &mut tail[0]);
    }
    for block in blocks.iter_mut() {
        if let LayoutBlock::Table(table) = block {
            for row in &mut table.rows {
                for cell in &mut row.cells {
                    apply_contextual_spacing_blocks(&mut cell.blocks);
                }
            }
        }
    }
}

/// Resolves each border group's interior edges in place: the upper
/// paragraph's bottom edge goes away and the lower one's top edge becomes
/// the `between` rule, which is also how the group paints. A boxed group
/// whose top and bottom offsets are the small symmetric default keeps its
/// interior room, as each paragraph carries its own box; a boxed group
/// with no offset, or a large frame offset on either edge, is one shared
/// frame, so its interior edges go away and the sides run through.
/// Resolving an already resolved group changes nothing, as the edges no
/// longer match.
fn resolve_grouped_borders(measured: &mut [MeasuredBlock]) {
    let own_box = |block: &ParagraphBlock| {
        paragraph_borders(block).is_some_and(|borders| {
            let side = border_extent(borders.left.as_ref()) > 0.0
                || border_extent(borders.right.as_ref()) > 0.0;
            let space =
                |edge: Option<&BorderStyle>| edge.and_then(|edge| edge.space).unwrap_or(0.0);
            let (top, bottom) = (space(borders.top.as_ref()), space(borders.bottom.as_ref()));
            // Offsets are px; 1pt is Word's default top/bottom border offset.
            side && top > 0.0 && top == bottom && top <= 4.0 / 3.0
        })
    };
    let grouped: Vec<bool> = measured
        .windows(2)
        .map(|pair| match (&pair[0].block, &pair[1].block) {
            (LayoutBlock::Paragraph(a), LayoutBlock::Paragraph(b)) => {
                borders_form_group(a, b) && !own_box(a) && !own_box(b)
            }
            _ => false,
        })
        .collect();
    for (i, &is_grouped) in grouped.iter().enumerate() {
        if !is_grouped {
            continue;
        }
        let (head, tail) = measured.split_at_mut(i + 1);
        if let LayoutBlock::Paragraph(previous) = &mut head[i].block
            && let Some(borders) = previous
                .attrs
                .as_mut()
                .and_then(|attrs| attrs.borders.as_mut())
        {
            borders.bottom = None;
        }
        if let LayoutBlock::Paragraph(current) = &mut tail[0].block
            && let Some(borders) = current
                .attrs
                .as_mut()
                .and_then(|attrs| attrs.borders.as_mut())
        {
            borders.top = borders.between.clone();
        }
    }
}

/// Zeroes the spacing that contextual, list and break rules suppress, as placement
/// does before it reads any spacing. Applying it again changes nothing.
#[doc(hidden)]
pub fn apply_contextual_spacing_measured(measured: &mut [MeasuredBlock]) {
    let flow = flow_indices(measured, |entry| &entry.block);
    if let Some(&first) = flow.first() {
        suppress_document_auto_before(&mut measured[first].block);
    }
    for k in 0..flow.len() {
        let (previous, current, next) = flow_window(measured, &flow, k);
        suppress_break_auto_before(&mut current.block, previous.map(|entry| &entry.block));
        suppress_list_auto_spacing(
            &mut current.block,
            previous.map(|entry| &entry.block),
            next.map(|entry| &entry.block),
        );
    }
    for i in 0..measured.len().saturating_sub(1) {
        let (head, tail) = measured.split_at_mut(i + 1);
        contextual_spacing_pair(&mut head[i].block, &mut tail[0].block);
    }
    resolve_grouped_borders(measured);
    for mb in measured.iter_mut() {
        if let LayoutBlock::Table(table) = &mut mb.block {
            for row in &mut table.rows {
                for cell in &mut row.cells {
                    apply_contextual_spacing_blocks(&mut cell.blocks);
                }
            }
        }
    }
}

/// Spacing before and after, and the borders, as one paragraph carries them.
type SpacingPair = (Option<f64>, Option<f64>, Option<ParagraphBorders>);

/// The spacing of every paragraph that placement may zero in place (see
/// [`apply_contextual_spacing_measured`]): flow paragraphs, and the paragraphs in
/// table cells at any depth. Recorded before placement, it turns the placed blocks
/// back into the blocks placement started from, without copying them first.
#[doc(hidden)]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlacementSpacing(Vec<SpacingPair>);

impl PlacementSpacing {
    pub fn record<'a>(blocks: impl IntoIterator<Item = &'a LayoutBlock>) -> Self {
        fn visit(block: &LayoutBlock, recorded: &mut Vec<SpacingPair>) {
            match block {
                LayoutBlock::Paragraph(paragraph) => {
                    let attrs = paragraph.attrs.as_ref();
                    let spacing = attrs.and_then(|attrs| attrs.spacing.as_ref());
                    let borders = attrs.and_then(|attrs| attrs.borders.as_ref());
                    if spacing.is_some() || borders.is_some() {
                        recorded.push((
                            spacing.and_then(|spacing| spacing.before),
                            spacing.and_then(|spacing| spacing.after),
                            borders.cloned(),
                        ));
                    }
                }
                LayoutBlock::Table(table) => {
                    for block in table
                        .rows
                        .iter()
                        .flat_map(|row| &row.cells)
                        .flat_map(|cell| &cell.blocks)
                    {
                        visit(block, recorded);
                    }
                }
                _ => {}
            }
        }
        let mut recorded = Vec::new();
        for block in blocks {
            visit(block, &mut recorded);
        }
        Self(recorded)
    }

    /// Puts the recorded spacing back into `blocks`, the blocks it was recorded
    /// from as placement left them.
    pub fn restore<'a>(&self, blocks: impl IntoIterator<Item = &'a mut LayoutBlock>) {
        fn visit(block: &mut LayoutBlock, recorded: &mut std::slice::Iter<'_, SpacingPair>) {
            match block {
                LayoutBlock::Paragraph(paragraph) => {
                    let has_recorded = paragraph
                        .attrs
                        .as_ref()
                        .is_some_and(|attrs| attrs.spacing.is_some() || attrs.borders.is_some());
                    if has_recorded {
                        let (before, after, borders) = recorded
                            .next()
                            .expect("spacing restored into the blocks it was recorded from");
                        if let Some(attrs) = paragraph.attrs.as_mut() {
                            if let Some(spacing) = attrs.spacing.as_mut() {
                                spacing.before = *before;
                                spacing.after = *after;
                            }
                            attrs.borders = borders.clone();
                        }
                    }
                }
                LayoutBlock::Table(table) => {
                    for block in table
                        .rows
                        .iter_mut()
                        .flat_map(|row| &mut row.cells)
                        .flat_map(|cell| &mut cell.blocks)
                    {
                        visit(block, recorded);
                    }
                }
                _ => {}
            }
        }
        let mut recorded = self.0.iter();
        for block in blocks {
            visit(block, &mut recorded);
        }
        debug_assert!(
            recorded.next().is_none(),
            "spacing restored into the blocks it was recorded from"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{BlockId, ParagraphAttrs, ParagraphBlock, ParagraphSpacing};
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    fn paragraph(style_id: Option<&str>, effective_style_id: Option<&str>) -> LayoutBlock {
        LayoutBlock::Paragraph(ParagraphBlock {
            sdt_groups: None,
            id: BlockId::Str("p".to_owned()),
            para_id: None,
            runs: Vec::new(),
            attrs: Some(ParagraphAttrs {
                style_id: style_id.map(str::to_owned),
                effective_style_id: effective_style_id.map(str::to_owned),
                contextual_spacing: Some(true),
                spacing: Some(ParagraphSpacing {
                    before: Some(8.0),
                    after: Some(8.0),
                    ..ParagraphSpacing::default()
                }),
                ..ParagraphAttrs::default()
            }),
            pm_start: None,
            pm_end: None,
        })
    }

    fn after(block: &LayoutBlock) -> f64 {
        match block {
            LayoutBlock::Paragraph(paragraph) => paragraph
                .attrs
                .as_ref()
                .and_then(|attrs| attrs.spacing.as_ref())
                .and_then(|spacing| spacing.after)
                .unwrap_or(-1.0),
            _ => -1.0,
        }
    }

    #[test]
    fn empty_paragraph_keeps_style_spacing_before() {
        let LayoutBlock::Paragraph(paragraph) = paragraph(Some("Heading"), None) else {
            unreachable!()
        };
        assert!(paragraph.runs.is_empty());
        assert_eq!(get_spacing_before(&paragraph), 8.0);
    }

    #[test]
    fn paragraph_border_room_rides_in_spacing() {
        let bordered = |before: f64, after: f64| {
            let block: LayoutBlock = serde_json::from_value(json!({
                "kind": "paragraph", "id": "bordered",
                "attrs": {
                    "spacing": {"before": before, "after": after},
                    "borders": {
                        "top": {"style": "solid", "width": 1, "space": 11},
                        "bottom": {"style": "solid", "width": 1, "space": 9}
                    }
                },
                "runs": [{"kind": "text", "text": "Title"}]
            }))
            .unwrap();
            let LayoutBlock::Paragraph(paragraph) = block else {
                unreachable!()
            };
            paragraph
        };
        // Spacing narrower than the border room stretches to cover it.
        let paragraph = bordered(4.0, 2.0);
        assert_eq!(get_spacing_before(&paragraph), 12.0);
        assert_eq!(get_spacing_after(&paragraph), 10.0);
        // Spacing that already covers the room is left alone.
        let paragraph = bordered(20.0, 14.0);
        assert_eq!(get_spacing_before(&paragraph), 20.0);
        assert_eq!(get_spacing_after(&paragraph), 14.0);
    }

    #[test]
    fn grouped_paragraph_borders_take_room_only_at_the_group_edges() {
        let bordered = |id: &str| {
            json!({
                "kind": "paragraph", "id": id,
                "attrs": {
                    "spacing": {"before": 0, "after": 0},
                    "borders": {
                        "top": {"style": "single", "width": 2, "space": 1},
                        "bottom": {"style": "single", "width": 2, "space": 1}
                    }
                },
                "runs": [{"kind": "text", "text": id}]
            })
        };
        let mut measured: Vec<MeasuredBlock> = ["a", "b", "c"]
            .into_iter()
            .map(|id| MeasuredBlock {
                block: serde_json::from_value(bordered(id)).unwrap(),
                measure: crate::types::BlockExtent::Paragraph(crate::types::ParagraphExtent {
                    lines: Vec::new(),
                    total_height: 0.0,
                }),
            })
            .collect();
        let unplaced = serde_json::to_value(&measured).unwrap();
        let spacing = PlacementSpacing::record(measured.iter().map(|entry| &entry.block));
        apply_contextual_spacing_measured(&mut measured);
        let spacing_of = |index: usize| match &measured[index].block {
            LayoutBlock::Paragraph(paragraph) => {
                (get_spacing_before(paragraph), get_spacing_after(paragraph))
            }
            _ => unreachable!(),
        };
        assert_eq!(spacing_of(0), (3.0, 0.0));
        assert_eq!(spacing_of(1), (0.0, 0.0));
        assert_eq!(spacing_of(2), (0.0, 3.0));
        let mut twice = measured.clone();
        apply_contextual_spacing_measured(&mut twice);
        assert_eq!(
            serde_json::to_value(&twice).unwrap(),
            serde_json::to_value(&measured).unwrap()
        );
        spacing.restore(measured.iter_mut().map(|entry| &mut entry.block));
        assert_eq!(serde_json::to_value(&measured).unwrap(), unplaced);

        // A boxed group at the small symmetric default offset keeps its
        // interior room; zero or large frame offsets share one frame.
        let boxed = |top_space: f64, bottom_space: f64| {
            let mut measured: Vec<MeasuredBlock> = ["x", "y"]
                .into_iter()
                .map(|id| {
                    let mut block = bordered(id);
                    block["attrs"]["borders"]["top"]["space"] = json!(top_space);
                    block["attrs"]["borders"]["bottom"]["space"] = json!(bottom_space);
                    block["attrs"]["borders"]["left"] =
                        json!({"style": "single", "width": 2, "space": 4});
                    block["attrs"]["borders"]["right"] =
                        json!({"style": "single", "width": 2, "space": 4});
                    MeasuredBlock {
                        block: serde_json::from_value(block).unwrap(),
                        measure: crate::types::BlockExtent::Paragraph(
                            crate::types::ParagraphExtent {
                                lines: Vec::new(),
                                total_height: 0.0,
                            },
                        ),
                    }
                })
                .collect();
            apply_contextual_spacing_measured(&mut measured);
            measured
                .iter()
                .map(|entry| match &entry.block {
                    LayoutBlock::Paragraph(paragraph) => {
                        (get_spacing_before(paragraph), get_spacing_after(paragraph))
                    }
                    _ => unreachable!(),
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(boxed(1.0, 1.0), [(3.0, 3.0), (3.0, 3.0)]);
        assert_eq!(boxed(0.0, 0.0), [(2.0, 0.0), (0.0, 2.0)]);
        assert_eq!(boxed(1.0, 41.0), [(3.0, 0.0), (0.0, 43.0)]);
    }

    #[test]
    fn inline_shapes_resolve_section_spacing_and_grid_recursively() {
        let fonts = crate::MeasureFonts::default();
        let _fonts = fonts.enter();
        let font = crate::register_measure_font_bytes(include_bytes!(
            "../../ooxml-text/tests/fonts/LiberationSans-Regular.ttf"
        ))
        .unwrap();
        let config = crate::measure_blocks::MeasurementConfig {
            font_chains: BTreeMap::from([("liberation sans|0|0".to_owned(), vec![font])]),
            defaults: json!({"fontFamily":"Liberation Sans","fontSize":12}),
            ..Default::default()
        };
        let paragraph = json!({
            "kind":"paragraph", "id":"inner", "runs":[{"kind":"text","text":"Box text"}],
            "attrs":{"spacing":{"beforeLines":100,"afterLines":200,"before":16,"after":32}}
        });
        let shape = |id: &str, inner_text: Vec<Value>, children: Vec<Value>| {
            json!({
                "id":id,"shapeType":"rect","geometryPath":[],"width":100,"height":100,
                "innerText":inner_text,"children":children
            })
        };
        let nested = shape("nested", vec![paragraph.clone()], vec![]);
        let carrier = json!({
            "kind":"paragraph","id":"carrier","runs":[{
                "kind":"image","src":"","width":100,"height":100,"inlineShape":nested
            }]
        });
        let child = shape("child", vec![paragraph.clone()], vec![]);
        let mut block: LayoutBlock = serde_json::from_value(json!({
            "kind":"paragraph","id":"outer","runs":[{
                "kind":"image","src":"","width":100,"height":100,
                "inlineShape":shape("box", vec![paragraph, carrier], vec![child])
            }]
        }))
        .unwrap();
        resolve_line_unit_spacing(&mut block, 32.0);
        resolve_doc_grid_pitch(&mut block, Some(32.0));
        crate::measure_blocks::measure_block(&mut block, 200.0, &config).unwrap();
        let value = serde_json::to_value(&block).unwrap();
        let shape = &value["runs"][0]["inlineShape"];
        assert_eq!(shape["innerMeasures"][0]["lines"][0]["lineHeight"], 32.0);
        for paragraph in [
            &shape["innerText"][0],
            &shape["innerText"][1]["runs"][0]["inlineShape"]["innerText"][0],
            &shape["children"][0]["innerText"][0],
        ] {
            assert_eq!(paragraph["attrs"]["spacing"]["before"], 32.0);
            assert_eq!(paragraph["attrs"]["spacing"]["after"], 64.0);
            assert_eq!(paragraph["attrs"]["docGridPitchPx"], 32.0);
        }
        resolve_doc_grid_pitch(&mut block, None);
        let value = serde_json::to_value(&block).unwrap();
        let shape = &value["runs"][0]["inlineShape"];
        for paragraph in [
            &shape["innerText"][0],
            &shape["innerText"][1]["runs"][0]["inlineShape"]["innerText"][0],
            &shape["children"][0]["innerText"][0],
        ] {
            assert!(paragraph["attrs"]["docGridPitchPx"].is_null());
        }
    }

    #[test]
    fn effective_default_matches_explicit_both_orders() {
        for (first, second) in [
            (
                paragraph(None, Some("Normal")),
                paragraph(Some("Normal"), None),
            ),
            (
                paragraph(Some("Normal"), None),
                paragraph(None, Some("Normal")),
            ),
        ] {
            let mut blocks = vec![first, second];
            apply_contextual_spacing_blocks(&mut blocks);
            assert_eq!(after(&blocks[0]), 0.0);
        }
    }

    #[test]
    fn custom_default_keeps_explicit_normal_distinct() {
        let mut blocks = vec![
            paragraph(None, Some("BodyDefault")),
            paragraph(Some("Normal"), None),
        ];
        apply_contextual_spacing_blocks(&mut blocks);
        assert_eq!(after(&blocks[0]), 8.0);
        let mut matched = vec![
            paragraph(None, Some("BodyDefault")),
            paragraph(Some("BodyDefault"), None),
        ];
        apply_contextual_spacing_blocks(&mut matched);
        assert_eq!(after(&matched[0]), 0.0);
    }

    #[test]
    fn contextual_spacing_applied_again_changes_nothing() {
        let measured = |block| crate::types::MeasuredBlock {
            block,
            measure: crate::types::BlockExtent::Paragraph(crate::types::ParagraphExtent {
                lines: Vec::new(),
                total_height: 0.0,
            }),
        };
        let mut once = vec![
            measured(paragraph(Some("Normal"), None)),
            measured(paragraph(Some("Normal"), None)),
            measured(paragraph(Some("Other"), None)),
            measured(paragraph(Some("Other"), None)),
        ];
        apply_contextual_spacing_measured(&mut once);
        let mut twice = once.clone();
        apply_contextual_spacing_measured(&mut twice);
        assert_eq!(after(&once[0].block), 0.0);
        assert_eq!(
            serde_json::to_value(&once).unwrap(),
            serde_json::to_value(&twice).unwrap()
        );
    }

    #[test]
    fn recorded_placement_spacing_turns_placed_blocks_back_into_the_unplaced_ones() {
        let paragraph = |id: &str, attrs: Value| json!({"kind": "paragraph", "id": id, "runs": [], "attrs": attrs});
        let contextual = |id: &str| {
            paragraph(
                id,
                json!({"styleId": "Normal", "contextualSpacing": true, "spacing": {"before": 6, "after": 6}}),
            )
        };
        let listed = |id: &str| {
            paragraph(
                id,
                json!({"numPr": {"numId": 3}, "spacing": {"before": 14, "after": 14, "beforeAuto": true, "afterAuto": true}}),
            )
        };
        let table = |id: &str, blocks: Vec<Value>| json!({"kind": "table", "id": id, "rows": [{"id": format!("{id}r"), "cells": [{"id": format!("{id}c"), "blocks": blocks}]}]});
        let blocks = vec![
            paragraph(
                "first",
                json!({"spacing": {"before": 14, "beforeAuto": true}}),
            ),
            contextual("c1"),
            contextual("c2"),
            // An empty paragraph's contextual spacing reaches into the first cell.
            contextual("c3"),
            table(
                "outer",
                vec![
                    contextual("cell1"),
                    contextual("cell2"),
                    listed("l1"),
                    listed("l2"),
                    table("inner", vec![contextual("deep1"), contextual("deep2")]),
                ],
            ),
            paragraph(
                "broken",
                json!({"pageBreakBefore": true, "spacing": {"before": 14, "after": 4, "beforeAuto": true}}),
            ),
            paragraph("plain", json!({})),
            listed("l3"),
            listed("l4"),
        ];
        let mut measured = blocks
            .into_iter()
            .map(|block| crate::types::MeasuredBlock {
                block: serde_json::from_value(block).unwrap(),
                measure: crate::types::BlockExtent::Paragraph(crate::types::ParagraphExtent {
                    lines: Vec::new(),
                    total_height: 0.0,
                }),
            })
            .collect::<Vec<_>>();
        let unplaced = serde_json::to_value(&measured).unwrap();
        let spacing = PlacementSpacing::record(measured.iter().map(|measured| &measured.block));
        apply_contextual_spacing_measured(&mut measured);
        let placed = serde_json::to_value(&measured).unwrap();
        for zeroed in [
            &placed[0]["block"]["attrs"]["spacing"]["before"],
            &placed[1]["block"]["attrs"]["spacing"]["after"],
            &placed[3]["block"]["attrs"]["spacing"]["after"],
            &placed[4]["block"]["rows"][0]["cells"][0]["blocks"][0]["attrs"]["spacing"]["after"],
            &placed[4]["block"]["rows"][0]["cells"][0]["blocks"][1]["attrs"]["spacing"]["before"],
            &placed[4]["block"]["rows"][0]["cells"][0]["blocks"][2]["attrs"]["spacing"]["after"],
            &placed[4]["block"]["rows"][0]["cells"][0]["blocks"][4]["rows"][0]["cells"][0]["blocks"]
                [0]["attrs"]["spacing"]["after"],
            &placed[5]["block"]["attrs"]["spacing"]["before"],
            &placed[7]["block"]["attrs"]["spacing"]["after"],
        ] {
            assert_eq!(zeroed, 0.0, "placement zeroes each kind of spacing");
        }
        spacing.restore(measured.iter_mut().map(|measured| &mut measured.block));
        assert_eq!(serde_json::to_value(&measured).unwrap(), unplaced);
    }

    #[test]
    fn differing_style_keeps_gap() {
        let mut blocks = vec![
            paragraph(None, Some("Normal")),
            paragraph(Some("Different"), None),
        ];
        apply_contextual_spacing_blocks(&mut blocks);
        assert_eq!(after(&blocks[0]), 8.0);
    }
}
