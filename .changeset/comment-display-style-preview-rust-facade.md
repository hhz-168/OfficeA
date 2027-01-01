---
'@betteroffice/docx': minor
---

**Breaking:** comment display helpers and paragraph-style preview/option resolution now run in Rust/WASM (`formatDate` stays JS). In browsers, `await preloadPureUtilsWasm()` before first synchronous use; Node/Bun need no preload.
