//! Rust port of `packages/docx/src/utils/tableSplitAlgorithm.ts`.
//!
//! JS numbers are `f64` throughout, including indices and spans, so the
//! port keeps `f64` and reproduces JS array-index, `slice`, `Array.from`
//! length, and template-string number formatting semantics for the
//! out-of-range inputs the TS original tolerates. The one identity check
//! in the original (`anchor === target`) becomes an explicit
//! `target_index`: `Some(i)` skips `anchors[i]`, `None` skips nothing
//! (target not present in the list). Served to TS through the resident
//! WASM facade (`pureTableSplit.ts`, D7 follow-up); parity is pinned by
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

// ---------------------------------------------------------------------------
// Resident facade boundary (stage 2-3 D7 follow-up): geometry crosses as
// flat `f64` slices so `NaN`/`Infinity`/`-0` keep their exact JS values
// (JSON would turn them into `null`/`0`). The opaque `CellAnchor::data`
// payload and the `createSplitCellData` callback never cross: the facade
// strips `data`, identifies the target by index (the JS `anchor ===
// target` check), and reattaches payloads by the source descriptors
// returned here, so payload reference identity and callback order are
// preserved. Plain `table_split_*` functions serve the native bindings;
// `pure_*` wasm wrappers follow the D7 naming.
//
// `compute_split_layout` flat input:
//   [target_index (-1 = target not in anchors), target row, col,
//    rowspan, colspan, rows, cols, total_rows, then per anchor
//    row, col, rowspan, colspan]
// Flat output:
//   [delta_rows, delta_cols, new_row_count, then per output anchor
//    kind (0 = existing anchor, 1 = new split cell), source (anchor
//    index for kind 0; is_original 0/1 for kind 1), row_offset,
//    col_offset, row, col, rowspan, colspan]
// Malformed flat input (out of contract; the facade always encodes
// well-formed geometry) yields an empty output.
//
// `build_anchor_maps` flat input is per-anchor row/col/rowspan/colspan;
// the output is JSON `{"byStart":[[key,index],...],
// "byCoveredSlot":[[key,index],...]}` in JS `Map` insertion order
// (keys are JS-formatted numbers, plain ASCII, so JSON is lossless).
// The facade rebuilds real `Map`s holding the caller's anchor objects.
// ---------------------------------------------------------------------------

pub fn table_split_layout_flat(input: &[f64]) -> Vec<f64> {
    if input.len() < 8 || (input.len() - 8) % 4 != 0 {
        return Vec::new();
    }
    let target_index = if input[0] >= 0.0 {
        Some(input[0] as usize)
    } else {
        None
    };
    let target = CellAnchor {
        data: (false, 0.0, 0.0, usize::MAX),
        row: input[1],
        col: input[2],
        rowspan: input[3],
        colspan: input[4],
    };
    let (rows, cols, total_rows) = (input[5], input[6], input[7]);
    let anchors: Vec<CellAnchor<(bool, f64, f64, usize)>> = input[8..]
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .map(|(index, fields)| CellAnchor {
            data: (false, 0.0, 0.0, index),
            row: fields[0],
            col: fields[1],
            rowspan: fields[2],
            colspan: fields[3],
        })
        .collect();
    let result = compute_split_layout(
        &anchors,
        target_index,
        &target,
        rows,
        cols,
        total_rows,
        |is_original, row_offset, col_offset| (true, row_offset, col_offset, is_original as usize),
    );
    let mut output = Vec::with_capacity(3 + result.anchors.len() * 8);
    output.push(result.delta_rows);
    output.push(result.delta_cols);
    output.push(result.new_row_count);
    for anchor in &result.anchors {
        let (is_split, row_offset, col_offset, source) = anchor.data;
        output.push(if is_split { 1.0 } else { 0.0 });
        output.push(source as f64);
        output.push(row_offset);
        output.push(col_offset);
        output.push(anchor.row);
        output.push(anchor.col);
        output.push(anchor.rowspan);
        output.push(anchor.colspan);
    }
    output
}

pub fn table_anchor_maps_json(input: &[f64]) -> String {
    if input.len() % 4 != 0 {
        return "{\"byStart\":[],\"byCoveredSlot\":[]}".to_owned();
    }
    let anchors: Vec<CellAnchor<()>> = input
        .as_chunks::<4>()
        .0
        .iter()
        .map(|fields| CellAnchor {
            data: (),
            row: fields[0],
            col: fields[1],
            rowspan: fields[2],
            colspan: fields[3],
        })
        .collect();
    let (by_start, by_covered_slot) = build_anchor_maps(&anchors);
    let entries = |map: &AnchorMap| {
        map.entries()
            .iter()
            .map(|(key, index)| serde_json::json!([key, index]))
            .collect::<Vec<_>>()
    };
    serde_json::json!({
        "byStart": entries(&by_start),
        "byCoveredSlot": entries(&by_covered_slot),
    })
    .to_string()
}

pub fn table_split_dialog_defaults_flat(rowspan: f64, colspan: f64) -> Vec<f64> {
    let defaults = compute_split_dialog_defaults(rowspan, colspan);
    vec![
        defaults.min_rows,
        defaults.min_cols,
        defaults.initial_rows,
        defaults.initial_cols,
    ]
}

#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_sum_column_widths(widths: &[f64], start: f64, span: f64) -> f64 {
    sum_column_widths(widths, start, span)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_redistribute_column_widths(
    existing: &[f64],
    start_col: f64,
    current_span: f64,
    target_span: f64,
) -> Vec<f64> {
    redistribute_column_widths(existing, start_col, current_span, target_span)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_compute_split_layout(input: &[f64]) -> Vec<f64> {
    table_split_layout_flat(input)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_build_anchor_maps(input: &[f64]) -> String {
    table_anchor_maps_json(input)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_compute_split_dialog_defaults(rowspan: f64, colspan: f64) -> Vec<f64> {
    table_split_dialog_defaults_flat(rowspan, colspan)
}
