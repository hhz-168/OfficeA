---
'@betteroffice/docx': minor
---

**Breaking:** style formatting merge now runs in Rust/WASM. In browsers, `await preloadPureUtilsWasm()` before first synchronous style resolution (or load the engine via `parseDocx`/a session); Node/Bun need no preload.
