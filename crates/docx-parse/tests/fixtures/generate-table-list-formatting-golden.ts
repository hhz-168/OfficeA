// Frozen: every section of table-list-formatting-golden.json was
// generated from the TS originals, which the D7 follow-ups replaced
// with Rust-backed re-export shims (formatting merge first, then table
// split / list state). This script now only carries the existing
// golden over verbatim and reports its counts; it must not regenerate
// any section from Rust or the facades, or parity becomes circular:
//   bun crates/docx-parse/tests/fixtures/generate-table-list-formatting-golden.ts
// Numbers that may be NaN/Infinity/-0 are f64 bit patterns (hex).

const frozen = JSON.parse(
  await Bun.file(new URL('./table-list-formatting-golden.json', import.meta.url)).text(),
) as Record<string, unknown[]>;

const golden = {
  sumColumnWidths: frozen.sumColumnWidths,
  redistributeColumnWidths: frozen.redistributeColumnWidths,
  computeSplitLayout: frozen.computeSplitLayout,
  buildAnchorMaps: frozen.buildAnchorMaps,
  computeSplitDialogDefaults: frozen.computeSplitDialogDefaults,
  listCreate: frozen.listCreate,
  listPredicates: frozen.listPredicates,
  listIndent: frozen.listIndent,
  listToggle: frozen.listToggle,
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
