import { beforeAll, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import {
  buildAnchorMaps,
  computeSplitDialogDefaults,
  computeSplitLayout,
  redistributeColumnWidths,
  sumColumnWidths,
  type CellAnchor,
} from './pureTableSplit';
import { preloadPureUtilsWasm } from './pureUtils';
import { engineKind } from './engineParse';

// Boundary parity: the table subset of the frozen batch-3 golden
// (generated from the TS originals, now a re-export shim) replayed
// through the real wasm boundary. Numbers are f64 bit patterns (hex)
// so NaN/Infinity/-0 compare exactly. Run with `bun test --isolate`
// like the other wasm routing tests.
const golden = JSON.parse(
  readFileSync(
    resolve(
      import.meta.dir,
      '../../../../crates/docx-parse/tests/fixtures/table-list-formatting-golden.json'
    ),
    'utf8'
  )
) as Record<string, never[]>;

const view = new DataView(new ArrayBuffer(8));
const fromBits = (hex: string): number => {
  view.setBigUint64(0, BigInt(`0x${hex}`));
  return view.getFloat64(0);
};
const sameNumber = (actual: number, expectedHex: string) => {
  const expected = fromBits(expectedHex);
  expect(Object.is(actual, expected) || (Number.isNaN(actual) && Number.isNaN(expected))).toBe(
    true
  );
};

type AnchorTuple = [string, number, number, number, number];
const toAnchor = ([data, row, col, rowspan, colspan]: AnchorTuple): CellAnchor<string> => ({
  data,
  row,
  col,
  rowspan,
  colspan,
});

beforeAll(async () => {
  if (engineKind !== 'native') {
    await preloadPureUtilsWasm(
      new Uint8Array(readFileSync(resolve(import.meta.dir, 'generated/parse/docx_parse_bg.wasm')))
    );
  }
});

test('sumColumnWidths matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.sumColumnWidths as {
    widths: string[];
    start: string;
    span: string;
    expected: string;
  }[]) {
    sameNumber(
      sumColumnWidths(c.widths.map(fromBits), fromBits(c.start), fromBits(c.span)),
      c.expected
    );
    checked++;
  }
  expect(checked).toBe(432);
});

test('redistributeColumnWidths matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.redistributeColumnWidths as {
    widths: string[];
    startCol: string;
    currentSpan: string;
    targetSpan: string;
    expected: string[];
  }[]) {
    const actual = redistributeColumnWidths(
      c.widths.map(fromBits),
      fromBits(c.startCol),
      fromBits(c.currentSpan),
      fromBits(c.targetSpan)
    );
    expect(actual.length).toBe(c.expected.length);
    actual.forEach((value, i) => sameNumber(value, c.expected[i]));
    checked++;
  }
  expect(checked).toBe(576);
});

test('computeSplitLayout matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.computeSplitLayout as {
    anchors: AnchorTuple[];
    targetIndex: number;
    target: AnchorTuple;
    rows: number;
    cols: number;
    totalRows: number;
    expected: {
      anchors: [string, string, string, string, string][];
      deltaRows: string;
      deltaCols: string;
      newRowCount: string;
    };
  }[]) {
    const anchors = c.anchors.map(toAnchor);
    const target = c.targetIndex >= 0 ? anchors[c.targetIndex] : toAnchor(c.target);
    const result = computeSplitLayout(
      anchors,
      target,
      c.rows,
      c.cols,
      c.totalRows,
      (isOriginal, r, col) => `new-${isOriginal}-${r}-${col}`
    );
    expect(result.anchors.length).toBe(c.expected.anchors.length);
    result.anchors.forEach((anchor, i) => {
      const [data, row, col, rowspan, colspan] = c.expected.anchors[i];
      expect(anchor.data).toBe(data);
      sameNumber(anchor.row, row);
      sameNumber(anchor.col, col);
      sameNumber(anchor.rowspan, rowspan);
      sameNumber(anchor.colspan, colspan);
    });
    sameNumber(result.deltaRows, c.expected.deltaRows);
    sameNumber(result.deltaCols, c.expected.deltaCols);
    sameNumber(result.newRowCount, c.expected.newRowCount);
    checked++;
  }
  expect(checked).toBe(53);
});

test('buildAnchorMaps matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.buildAnchorMaps as {
    anchors: AnchorTuple[];
    byStart: [string, number][];
    byCoveredSlot: [string, number][];
  }[]) {
    const anchors = c.anchors.map(toAnchor);
    const { byStart, byCoveredSlot } = buildAnchorMaps(anchors);
    const entries = (m: Map<string, CellAnchor<string>>) =>
      [...m.entries()].map(([key, anchor]) => [key, anchors.indexOf(anchor)]);
    expect(entries(byStart)).toEqual(c.byStart);
    expect(entries(byCoveredSlot)).toEqual(c.byCoveredSlot);
    checked++;
  }
  expect(checked).toBe(5);
});

test('computeSplitDialogDefaults matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.computeSplitDialogDefaults as {
    rowspan: string;
    colspan: string;
    expected: string[];
  }[]) {
    const actual = computeSplitDialogDefaults(fromBits(c.rowspan), fromBits(c.colspan));
    [actual.minRows, actual.minCols, actual.initialRows, actual.initialCols].forEach(
      (value, i) => sameNumber(value, c.expected[i])
    );
    checked++;
  }
  expect(checked).toBe(54);
});
