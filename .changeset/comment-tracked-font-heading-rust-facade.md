---
'@betteroffice/docx': minor
---

**Breaking:** comment id allocation/factory, tracked content-control visiting, embedded-font de-obfuscation, and the legacy heading collector now run in Rust/WASM. In browsers, `await preloadPureUtilsWasm()` before first synchronous use (or load the engine via `parseDocx`/a session); Node/Bun need no preload.
