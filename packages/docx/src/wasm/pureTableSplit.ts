/**
 * Resident WASM facade for the Rust table split algorithm
 * (`table_split.rs`, D7 follow-up). Geometry crosses as flat `f64` so
 * `NaN`/`Infinity`/`-0` keep their exact JS values; the opaque
 * `CellAnchor.data` payload and the split-cell factory never cross —
 * payloads are reattached by source index, preserving reference
 * identity and factory call order. Browser sync calls need
 * `preloadPureUtilsWasm()` first (hard fail, no TS fallback); Node/Bun
 * disk-init via `ensure()`.
 */

import { pureUtilsGlue } from './pureUtils';

/** A cell's position and span within the logical grid. */
export interface CellAnchor<T> {
  /** Opaque payload — the caller's cell type (TableCell, etc.) */
  data: T;
  row: number;
  col: number;
  rowspan: number;
  colspan: number;
}

/** Parameters describing the split target. */
export interface SplitTarget {
  row: number;
  col: number;
  rowspan: number;
  colspan: number;
}

/** Result of `computeSplitLayout`. */
export interface SplitLayoutResult<T> {
  /** All anchors after the split (neighbors adjusted + new split cells). */
  anchors: CellAnchor<T>[];
  deltaRows: number;
  deltaCols: number;
  newRowCount: number;
}

type TableSplitExports = {
  pure_sum_column_widths(widths: Float64Array, start: number, span: number): number;
  pure_redistribute_column_widths(
    existing: Float64Array,
    startCol: number,
    currentSpan: number,
    targetSpan: number
  ): ArrayLike<number>;
  pure_compute_split_layout(input: Float64Array): ArrayLike<number>;
  pure_build_anchor_maps(input: Float64Array): string;
  pure_compute_split_dialog_defaults(rowspan: number, colspan: number): ArrayLike<number>;
};

let capabilityChecked = false;

function tableSplitGlue(): TableSplitExports {
  const glue = pureUtilsGlue() as unknown as TableSplitExports;
  if (!capabilityChecked) {
    if (typeof glue.pure_compute_split_layout !== 'function') {
      throw new Error(
        'Table split wasm exports are missing (pure_compute_split_layout); the wasm ' +
          'asset and JS glue appear to come from different versions — align the package ' +
          'version or refresh the asset cache'
      );
    }
    capabilityChecked = true;
  }
  return glue;
}

export function sumColumnWidths(widths: number[], start: number, span: number): number {
  return tableSplitGlue().pure_sum_column_widths(Float64Array.from(widths), start, span);
}

/**
 * Redistribute column widths when splitting a cell's column span.
 *
 * @param existing   Current column widths array for the whole table.
 * @param startCol   First column of the cell being split.
 * @param currentSpan Current column span of the cell.
 * @param targetSpan  Desired column span after split.
 * @returns New column widths array with the split applied.
 */
export function redistributeColumnWidths(
  existing: number[],
  startCol: number,
  currentSpan: number,
  targetSpan: number
): number[] {
  return Array.from(
    tableSplitGlue().pure_redistribute_column_widths(
      Float64Array.from(existing),
      startCol,
      currentSpan,
      targetSpan
    )
  );
}

/**
 * Compute the new anchor layout after splitting a target cell.
 *
 * This is the core algorithm. It adjusts neighbor spans, shifts positions for
 * inserted rows/cols, and creates placeholder anchors for the new split cells.
 *
 * @param anchors     All cell anchors in the current table.
 * @param target      The anchor being split.
 * @param rows        Number of rows the target should become.
 * @param cols        Number of columns the target should become.
 * @param totalRows   Current total row count.
 * @param createSplitCellData  Factory to create `data` for each new split cell.
 *   Called with `(isOriginal, rowOffset, colOffset)` — `isOriginal` is true for
 *   the top-left cell that retains the original content.
 */
export function computeSplitLayout<T>(
  anchors: CellAnchor<T>[],
  target: CellAnchor<T>,
  rows: number,
  cols: number,
  totalRows: number,
  createSplitCellData: (isOriginal: boolean, rowOffset: number, colOffset: number) => T
): SplitLayoutResult<T> {
  const input = new Float64Array(8 + anchors.length * 4);
  input[0] = anchors.indexOf(target);
  input[1] = target.row;
  input[2] = target.col;
  input[3] = target.rowspan;
  input[4] = target.colspan;
  input[5] = rows;
  input[6] = cols;
  input[7] = totalRows;
  anchors.forEach((anchor, i) => {
    const base = 8 + i * 4;
    input[base] = anchor.row;
    input[base + 1] = anchor.col;
    input[base + 2] = anchor.rowspan;
    input[base + 3] = anchor.colspan;
  });
  const out = tableSplitGlue().pure_compute_split_layout(input);
  const nextAnchors: CellAnchor<T>[] = [];
  for (let base = 3; base + 8 <= out.length; base += 8) {
    const isSplit = out[base] === 1;
    nextAnchors.push({
      data: isSplit
        ? createSplitCellData(out[base + 1] === 1, out[base + 2], out[base + 3])
        : anchors[out[base + 1]].data,
      row: out[base + 4],
      col: out[base + 5],
      rowspan: out[base + 6],
      colspan: out[base + 7],
    });
  }
  return { anchors: nextAnchors, deltaRows: out[0], deltaCols: out[1], newRowCount: out[2] };
}

/**
 * Build lookup maps from an anchor list — by start position and by covered slot.
 */
export function buildAnchorMaps<T>(anchors: CellAnchor<T>[]): {
  byStart: Map<string, CellAnchor<T>>;
  byCoveredSlot: Map<string, CellAnchor<T>>;
} {
  const input = new Float64Array(anchors.length * 4);
  anchors.forEach((anchor, i) => {
    const base = i * 4;
    input[base] = anchor.row;
    input[base + 1] = anchor.col;
    input[base + 2] = anchor.rowspan;
    input[base + 3] = anchor.colspan;
  });
  const parsed = JSON.parse(tableSplitGlue().pure_build_anchor_maps(input)) as {
    byStart: [string, number][];
    byCoveredSlot: [string, number][];
  };
  const toMap = (entries: [string, number][]) =>
    new Map(entries.map(([key, index]) => [key, anchors[index]] as const));
  return { byStart: toMap(parsed.byStart), byCoveredSlot: toMap(parsed.byCoveredSlot) };
}

/**
 * Compute the initial dialog values for a split-cell dialog.
 */
export function computeSplitDialogDefaults(rowspan: number, colspan: number) {
  const out = tableSplitGlue().pure_compute_split_dialog_defaults(rowspan, colspan);
  return { minRows: out[0], minCols: out[1], initialRows: out[2], initialCols: out[3] };
}
