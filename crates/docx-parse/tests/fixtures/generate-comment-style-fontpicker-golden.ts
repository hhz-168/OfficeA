// Frozen golden (stage 2-3 D7 follow-up): the TS originals for
// comments/commentBodyText/stylePreview are now re-export shims, with
// implementations in Rust behind the resident WASM facade. Every
// section is carried over verbatim from the existing golden and must not
// be regenerated from Rust or the facade output (the font-picker
// sections carry over too, ahead of their own facade batch):
//   bun crates/docx-parse/tests/fixtures/generate-comment-style-fontpicker-golden.ts
// Numbers that may be NaN/Infinity/-0 are f64 bit patterns (hex);
// strings JS may slice into lone surrogates are UTF-16 code-unit arrays.

const goldenUrl = new URL('./comment-style-fontpicker-golden.json', import.meta.url);
const golden = JSON.parse(await Bun.file(goldenUrl).text()) as Record<string, unknown>;
const counts = Object.fromEntries(
  Object.entries(golden).map(([k, v]) => [k, Array.isArray(v) ? v.length : 1]),
);
console.log(counts, 'total', Object.values(counts).reduce((a, b) => a + b, 0));
await Bun.write(goldenUrl, JSON.stringify(golden));
