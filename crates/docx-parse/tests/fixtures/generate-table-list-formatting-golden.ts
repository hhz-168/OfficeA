// Regenerates the table/list sections of table-list-formatting-golden.json
// from the TS originals:
//   bun crates/docx-parse/tests/fixtures/generate-table-list-formatting-golden.ts
// The formatting-merge sections are frozen: their TS originals were
// deleted in the D7 follow-up, so they are carried over verbatim from
// the existing golden and must not be regenerated from Rust or the
// facade. Numbers that may be NaN/Infinity/-0 are f64 bit patterns (hex).
import * as table from '../../../../packages/docx/src/utils/tableSplitAlgorithm';
import * as list from '../../../../packages/docx/src/utils/listState';

const view = new DataView(new ArrayBuffer(8));
const bits = (n: number) => {
  view.setFloat64(0, n);
  return view.getBigUint64(0).toString(16).padStart(16, '0');
};

let state = 0x3_3;
const rand = () => {
  state = (state + 0x6d2b79f5) | 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const pick = <T,>(xs: readonly T[]): T => xs[Math.floor(rand() * xs.length)];
const int = (lo: number, hi: number) => lo + Math.floor(rand() * (hi - lo + 1));

// --- tableSplitAlgorithm -------------------------------------------------

const widthPools: number[][] = [
  [], [100], [100, 200, 300], [0, 0, 0], [33, 33, 34], [-50, 100, 25],
  [10.5, 20.25, 30.125], [1e9, 1, 1], [NaN, 100], [Infinity, 100],
  [100, -0, 50], Array.from({ length: 12 }, (_, i) => (i + 1) * 37),
];
for (let i = 0; i < 60; i++) {
  widthPools.push(Array.from({ length: int(0, 8) }, () => int(-100, 500) + pick([0, 0.5, 0.25])));
}
const indexPool = [0, 1, 2, 3, 5, -1, -3, 0.5, 1.5, NaN, Infinity, -0, 100];
const spanPool = [0, 1, 2, 3, 4, -1, 0.5, 2.5, NaN, Infinity, -0];

const sumCases: unknown[] = [];
for (const widths of widthPools) {
  for (let i = 0; i < 6; i++) {
    const start = pick(indexPool);
    const span = pick(spanPool);
    sumCases.push({
      widths: widths.map(bits), start: bits(start), span: bits(span),
      expected: bits(table.sumColumnWidths(widths, start, span)),
    });
  }
}

const redistributeCases: unknown[] = [];
for (const widths of widthPools) {
  for (let i = 0; i < 8; i++) {
    const startCol = pick(indexPool);
    const currentSpan = pick(spanPool);
    const targetSpan = pick([0, 1, 2, 3, 4, 5, -1, 0.5, 2.5, NaN, -0]);
    redistributeCases.push({
      widths: widths.map(bits), startCol: bits(startCol),
      currentSpan: bits(currentSpan), targetSpan: bits(targetSpan),
      expected: table
        .redistributeColumnWidths(widths, startCol, currentSpan, targetSpan)
        .map(bits),
    });
  }
}

type Anchor = table.CellAnchor<string>;
const anchor = (data: string, row: number, col: number, rowspan = 1, colspan = 1): Anchor =>
  ({ data, row, col, rowspan, colspan });
const grid = (rows: number, cols: number): Anchor[] => {
  const out: Anchor[] = [];
  for (let r = 0; r < rows; r++)
    for (let c = 0; c < cols; c++) out.push(anchor(`c${r}-${c}`, r, c));
  return out;
};
const layoutScenarios: Array<{
  anchors: Anchor[]; targetIndex: number; rows: number; cols: number; totalRows: number;
}> = [
  { anchors: grid(3, 3), targetIndex: 4, rows: 2, cols: 2, totalRows: 3 },
  { anchors: grid(3, 3), targetIndex: 0, rows: 1, cols: 3, totalRows: 3 },
  { anchors: grid(2, 4), targetIndex: 7, rows: 3, cols: 1, totalRows: 2 },
  { anchors: [anchor('a', 0, 0, 2, 2), anchor('b', 0, 2), anchor('c', 1, 2), anchor('d', 2, 0, 1, 3)],
    targetIndex: 0, rows: 3, cols: 3, totalRows: 3 },
  { anchors: [anchor('a', 0, 0, 2, 2), anchor('b', 0, 2), anchor('c', 1, 2), anchor('d', 2, 0, 1, 3)],
    targetIndex: 0, rows: 1, cols: 1, totalRows: 3 },
  { anchors: [anchor('a', 0, 0), anchor('b', 0, 1, 3, 1), anchor('c', 1, 0), anchor('d', 2, 0)],
    targetIndex: 0, rows: 2, cols: 2, totalRows: 3 },
  { anchors: grid(2, 2), targetIndex: 1, rows: 0, cols: 2, totalRows: 2 },
  { anchors: grid(2, 2), targetIndex: 1, rows: 2, cols: 0, totalRows: 2 },
  { anchors: grid(2, 2), targetIndex: 1, rows: 2.5, cols: 1.5, totalRows: 2 },
  { anchors: grid(2, 2), targetIndex: -1, rows: 2, cols: 2, totalRows: 2 },
  { anchors: [anchor('x', 0, 0), anchor('x', 0, 0), anchor('y', 0, 1)],
    targetIndex: 1, rows: 2, cols: 1, totalRows: 1 },
  { anchors: [], targetIndex: -1, rows: 2, cols: 3, totalRows: 0 },
  { anchors: [anchor('a', -1, -2, 2, 2), anchor('b', 1, 0)], targetIndex: 0, rows: 3, cols: 3, totalRows: 2 },
];
for (let i = 0; i < 40; i++) {
  const anchors = grid(int(1, 4), int(1, 4)).map((a) =>
    rand() < 0.25 ? { ...a, rowspan: int(1, 3), colspan: int(1, 3) } : a);
  layoutScenarios.push({
    anchors,
    targetIndex: int(0, anchors.length - 1),
    rows: int(0, 4), cols: int(0, 4), totalRows: int(1, 5),
  });
}
const layoutCases = layoutScenarios.map(({ anchors, targetIndex, rows, cols, totalRows }) => {
  const target = targetIndex >= 0 ? anchors[targetIndex] : anchor('ghost', 0, 0, 1, 1);
  const result = table.computeSplitLayout(
    anchors, target, rows, cols, totalRows,
    (isOriginal, r, c) => `new-${isOriginal}-${r}-${c}`,
  );
  return {
    anchors: anchors.map((a) => [a.data, a.row, a.col, a.rowspan, a.colspan]),
    targetIndex,
    target: [target.data, target.row, target.col, target.rowspan, target.colspan],
    rows, cols, totalRows,
    expected: {
      anchors: result.anchors.map((a) => [a.data, bits(a.row), bits(a.col), bits(a.rowspan), bits(a.colspan)]),
      deltaRows: bits(result.deltaRows),
      deltaCols: bits(result.deltaCols),
      newRowCount: bits(result.newRowCount),
    },
  };
});

const mapScenarios: Anchor[][] = [
  grid(2, 3),
  [anchor('a', 0, 0, 2, 2), anchor('b', 0, 1), anchor('c', 1, 1, 2, 2)],
  [anchor('a', -1, -2), anchor('b', 0.5, 1.5, 2, 1), anchor('c', 1 / 3, 1e21)],
  [anchor('a', 0, 0, 0, 3), anchor('b', 1, 1, 2, 0), anchor('c', 2, 2, -1, 2)],
  [],
];
const mapCases = mapScenarios.map((anchors) => {
  const { byStart, byCoveredSlot } = table.buildAnchorMaps(anchors);
  const entries = (m: Map<string, Anchor>) =>
    [...m.entries()].map(([k, a]) => [k, anchors.indexOf(a)]);
  return {
    anchors: anchors.map((a) => [a.data, a.row, a.col, a.rowspan, a.colspan]),
    byStart: entries(byStart),
    byCoveredSlot: entries(byCoveredSlot),
  };
});

const dialogCases = [0, 1, 2, 3, -1, 0.5, NaN, Infinity, -0].flatMap((rowspan) =>
  [0, 1, 2, -2, 1.5, NaN].map((colspan) => {
    const d = table.computeSplitDialogDefaults(rowspan, colspan);
    return {
      rowspan: bits(rowspan), colspan: bits(colspan),
      expected: [bits(d.minRows), bits(d.minCols), bits(d.initialRows), bits(d.initialCols)],
    };
  }),
);

// --- listState -----------------------------------------------------------

const encodeState = (s: list.ListState | undefined) =>
  s === undefined ? null : {
    type: s.type, level: bits(s.level), isInList: s.isInList,
    numId: s.numId === undefined ? null : bits(s.numId),
  };
const levelPool = [0, 1, 2, 7, 8, 9, -1, 0.5, NaN, Infinity, -Infinity, -0];
const createCases = levelPool.flatMap((level) =>
  [undefined, 0, 3, NaN, -0].map((numId) => ({
    level: bits(level), numId: numId === undefined ? null : bits(numId),
    bullet: encodeState(list.createBulletListState(level, numId)),
    numbered: encodeState(list.createNumberedListState(level, numId)),
  })),
);
const statePool: Array<list.ListState | undefined> = [
  undefined,
  list.createDefaultListState(),
  list.createBulletListState(0), list.createBulletListState(3, 7),
  list.createNumberedListState(2, 9), list.createNumberedListState(8),
  { type: 'bullet', level: 5, isInList: false },
  { type: 'none', level: 4, isInList: true, numId: 2 },
  { type: 'numbered', level: NaN, isInList: true },
];
const predicateCases = statePool.map((s) => ({
  state: encodeState(s),
  bullet: list.isBulletListState(s),
  numbered: list.isNumberedListState(s),
  any: list.isAnyListState(s),
}));
const indentCases = [...levelPool, ...Array.from({ length: 40 }, () => rand() * 14 - 3)].map(
  (level) => ({
    level: bits(level),
    next: bits(list.getNextIndentLevel(level)),
    previous: bits(list.getPreviousIndentLevel(level)),
  }),
);
const toggleCases = statePool.flatMap((s) =>
  (['bullet', 'numbered', 'none'] as const).map((targetType) => ({
    state: encodeState(s), targetType,
    expected: encodeState(list.toggleListType(s, targetType)),
  })),
);

const frozen = JSON.parse(
  await Bun.file(new URL('./table-list-formatting-golden.json', import.meta.url)).text(),
) as Record<string, unknown[]>;

const golden = {
  sumColumnWidths: sumCases,
  redistributeColumnWidths: redistributeCases,
  computeSplitLayout: layoutCases,
  buildAnchorMaps: mapCases,
  computeSplitDialogDefaults: dialogCases,
  listCreate: createCases,
  listPredicates: predicateCases,
  listIndent: indentCases,
  listToggle: toggleCases,
  // Frozen formatting-merge sections (see header): carried over verbatim.
  mergeTextFormatting: frozen.mergeTextFormatting,
  mergeStyleRunFormatting: frozen.mergeStyleRunFormatting,
  mergeParagraphFormatting: frozen.mergeParagraphFormatting,
};
const counts = Object.fromEntries(
  Object.entries(golden).map(([k, v]) => [k, (v as unknown[]).length]),
);
console.log(counts, 'total', Object.values(counts).reduce((a, b) => a + b, 0));
await Bun.write(
  new URL('./table-list-formatting-golden.json', import.meta.url),
  JSON.stringify(golden),
);
