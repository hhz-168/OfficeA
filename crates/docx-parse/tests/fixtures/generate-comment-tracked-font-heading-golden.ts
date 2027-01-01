// Frozen golden (stage 2-3 D7 follow-up): the TS originals for
// commentIdAllocator/commentFactory/trackedControlContent/
// fontDeobfuscation/headingCollector are now re-export shims or deleted,
// with implementations in Rust behind the resident WASM facade. Every
// section is carried over verbatim from the existing golden and must not
// be regenerated from Rust or the facade output:
//   bun crates/docx-parse/tests/fixtures/generate-comment-tracked-font-heading-golden.ts
// Numbers that may be NaN/Infinity/-0 are f64 bit patterns (hex).

const goldenUrl = new URL('./comment-tracked-font-heading-golden.json', import.meta.url);
const golden = JSON.parse(await Bun.file(goldenUrl).text()) as Record<string, unknown>;
const counts = Object.fromEntries(
  Object.entries(golden).map(([k, v]) => [k, Array.isArray(v) ? v.length : 1]),
);
console.log(counts, 'total', Object.values(counts).reduce((a, b) => a + b, 0));
await Bun.write(goldenUrl, JSON.stringify(golden));
