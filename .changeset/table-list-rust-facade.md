---
'@betteroffice/docx': minor
---

**Breaking:** table split and list-state helpers now run in Rust/WASM. In browsers, `await preloadPureUtilsWasm()` before first synchronous call (or load the engine via `parseDocx`/a session); Node/Bun need no preload.
