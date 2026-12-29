//! Rust port of `packages/docx/src/utils/tableSplitAlgorithm.ts`.
//!
//! JS numbers are `f64` throughout, including indices and spans, so the
//! port keeps `f64` and reproduces JS array-index, `slice`, `Array.from`
//! length, and template-string number formatting semantics for the
//! out-of-range inputs the TS original tolerates. The one identity check
//! in the original (`anchor === target`) becomes an explicit
//! `target_index`: `Some(i)` skips `anchors[i]`, `None` skips nothing
//! (target not present in the list). TS call sites stay until a resident
//! WASM facade can serve them synchronously; parity is pinned by
//! `tests/table_list_formatting_parity.rs`.

use crate::pure_utils::js_max;

/// A cell's position and span within the logical grid.
#[derive(Clone, Debug, PartialEq)]
pub struct CellAnchor<T> {
    /// Opaque payload — the caller's cell type.
    pub data: T,
    pub row: f64,
    pub col: f64,
    pub rowspan: f64,
    pub colspan: f64,
}

/// Parameters describing the split target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitTarget {
    pub row: f64,
    pub col: f64,
    pub rowspan: f64,
    pub colspan: f64,
}

/// Result of [`compute_split_layout`].
#[derive(Clone, Debug, PartialEq)]
pub struct SplitLayoutResult<T> {
    /// All anchors after the split (neighbors adjusted + new split cells).
    pub anchors: Vec<CellAnchor<T>>,
    pub delta_rows: f64,
    pub delta_cols: f64,
    pub new_row_count: f64,
}

/// JS `widths[i]` for a numeric `i`: only a non-negative integer index
/// within bounds reads an element; anything else is `undefined`, which
/// poisons the running total to `NaN` exactly as in JS.
fn js_index(widths: &[f64], i: f64) -> f64 {
    if i >= 0.0 && i.fract() == 0.0 && i < widths.len() as f64 {
        widths[i as usize]
    } else {
        f64::NAN
    }
}

pub fn sum_column_widths(widths: &[f64], start: f64, span: f64) -> f64 {
    let mut total = 0.0;
    let mut i = start;
    while i < start + span && i < widths.len() as f64 {
        total += js_index(widths, i);
        i += 1.0;
    }
    total
}

/// JS `Array.prototype.slice(from)` index resolution (the two-argument
/// form with `from` only, as used by the original): truncate toward
/// zero, `NaN` becomes 0, negatives count from the end, clamp to
/// `[0, len]`.
fn js_slice_from(len: usize, from: f64) -> usize {
    let len_f = len as f64;
    let mut start = if from.is_nan() { 0.0 } else { from.trunc() };
    if start < 0.0 {
        start = js_max(len_f + start, 0.0);
    } else if start > len_f {
        start = len_f;
    }
    start as usize
}

/// JS `Array.from({ length })` length resolution (`ToLength`): truncate
/// toward zero, `NaN`/negatives become 0. The TS original would throw
/// `RangeError` past 2^32-1; the port caps allocation at the same bound
/// by saturating, which only diverges on inputs that throw in JS.
fn js_array_length(length: f64) -> usize {
    if length.is_nan() || length <= 0.0 {
        0
    } else {
        length.trunc().min(4_294_967_295.0) as usize
    }
}

/// Redistribute column widths when splitting a cell's column span.
pub fn redistribute_column_widths(
    existing: &[f64],
    start_col: f64,
    current_span: f64,
    target_span: f64,
) -> Vec<f64> {
    let slice_width = sum_column_widths(existing, start_col, current_span);
    let segment_width = (slice_width / js_max(target_span, 1.0)).floor();
    let remainder = slice_width - segment_width * target_span;
    let replacement: Vec<f64> = (0..js_array_length(target_span))
        .map(|i| segment_width + if (i as f64) < remainder { 1.0 } else { 0.0 })
        .collect();

    let head_end = js_slice_from(existing.len(), start_col);
    let tail_start = js_slice_from(existing.len(), start_col + current_span);
    let mut result = Vec::with_capacity(head_end + replacement.len() + existing.len() - tail_start);
    result.extend_from_slice(&existing[..head_end]);
    result.extend_from_slice(&replacement);
    result.extend_from_slice(&existing[tail_start..]);
    result
}

/// Compute the new anchor layout after splitting a target cell.
///
/// `target_index` identifies the target inside `anchors` for the JS
/// `anchor === target` skip; pass `None` when the target is not an
/// element of `anchors`. `create_split_cell_data` is called with
/// `(is_original, row_offset, col_offset)` for each new split cell.
pub fn compute_split_layout<T, F>(
    anchors: &[CellAnchor<T>],
    target_index: Option<usize>,
    target: &CellAnchor<T>,
    rows: f64,
    cols: f64,
    total_rows: f64,
    mut create_split_cell_data: F,
) -> SplitLayoutResult<T>
where
    T: Clone,
    F: FnMut(bool, f64, f64) -> T,
{
    let delta_rows = rows - target.rowspan;
    let delta_cols = cols - target.colspan;
    let new_row_count = total_rows + delta_rows;

    let target_row_end = target.row + target.rowspan;
    let target_col_end = target.col + target.colspan;

    let mut next_anchors: Vec<CellAnchor<T>> = Vec::new();

    for (index, anchor) in anchors.iter().enumerate() {
        if Some(index) == target_index {
            continue;
        }
        let row_end = anchor.row + anchor.rowspan;
        let col_end = anchor.col + anchor.colspan;
        let row_intersects_band = anchor.row < target_row_end && row_end > target.row;
        let col_intersects_band = anchor.col < target_col_end && col_end > target.col;

        next_anchors.push(CellAnchor {
            data: anchor.data.clone(),
            row: if anchor.row >= target_row_end {
                anchor.row + delta_rows
            } else {
                anchor.row
            },
            col: if anchor.col >= target_col_end {
                anchor.col + delta_cols
            } else {
                anchor.col
            },
            rowspan: anchor.rowspan
                + if delta_rows > 0.0 && row_intersects_band && !col_intersects_band {
                    delta_rows
                } else {
                    0.0
                },
            colspan: anchor.colspan
                + if delta_cols > 0.0 && col_intersects_band && !row_intersects_band {
                    delta_cols
                } else {
                    0.0
                },
        });
    }

    let mut row_offset = 0.0;
    while row_offset < rows {
        let mut col_offset = 0.0;
        while col_offset < cols {
            let is_original = row_offset == 0.0 && col_offset == 0.0;
            next_anchors.push(CellAnchor {
                data: create_split_cell_data(is_original, row_offset, col_offset),
                row: target.row + row_offset,
                col: target.col + col_offset,
                rowspan: 1.0,
                colspan: 1.0,
            });
            col_offset += 1.0;
        }
        row_offset += 1.0;
    }

    SplitLayoutResult {
        anchors: next_anchors,
        delta_rows,
        delta_cols,
        new_row_count,
    }
}

/// JS template-string number formatting (`` `${n}` ``).
fn js_number_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    let mut buffer = ryu_js::Buffer::new();
    buffer.format_finite(value).to_owned()
}

/// Insertion-ordered string map matching JS `Map` semantics for the
/// anchor lookups: setting an existing key overwrites the value but
/// keeps its original position. Values are indices into the anchor
/// slice passed to [`build_anchor_maps`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnchorMap {
    entries: Vec<(String, usize)>,
}

impl AnchorMap {
    fn set(&mut self, key: String, value: usize) {
        if let Some(existing) = self.entries.iter_mut().find(|(k, _)| *k == key) {
            existing.1 = value;
        } else {
            self.entries.push((key, value));
        }
    }

    pub fn get(&self, key: &str) -> Option<usize> {
        self.entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, value)| *value)
    }

    pub fn entries(&self) -> &[(String, usize)] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Build lookup maps from an anchor list — by start position and by
/// covered slot. Keys are `` `${row}-${col}` `` with JS number
/// formatting; values are indices into `anchors`.
pub fn build_anchor_maps<T>(anchors: &[CellAnchor<T>]) -> (AnchorMap, AnchorMap) {
    let mut by_start = AnchorMap::default();
    let mut by_covered_slot = AnchorMap::default();

    for (index, anchor) in anchors.iter().enumerate() {
        by_start.set(
            format!(
                "{}-{}",
                js_number_string(anchor.row),
                js_number_string(anchor.col)
            ),
            index,
        );
        let mut row = anchor.row;
        while row < anchor.row + anchor.rowspan {
            let mut col = anchor.col;
            while col < anchor.col + anchor.colspan {
                by_covered_slot.set(
                    format!("{}-{}", js_number_string(row), js_number_string(col)),
                    index,
                );
                col += 1.0;
            }
            row += 1.0;
        }
    }

    (by_start, by_covered_slot)
}

/// Initial dialog values for a split-cell dialog.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitDialogDefaults {
    pub min_rows: f64,
    pub min_cols: f64,
    pub initial_rows: f64,
    pub initial_cols: f64,
}

pub fn compute_split_dialog_defaults(rowspan: f64, colspan: f64) -> SplitDialogDefaults {
    let is_merged = rowspan > 1.0 || colspan > 1.0;
    SplitDialogDefaults {
        min_rows: rowspan,
        min_cols: colspan,
        initial_rows: rowspan,
        initial_cols: if is_merged { colspan } else { colspan + 1.0 },
    }
}
