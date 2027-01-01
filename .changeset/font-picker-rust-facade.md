---
'@betteroffice/docx': minor
---

**Breaking:** document font-picker selection/exclusion and `normalizeFontFamilies` now run in Rust/WASM (the render probe and dev warning stay JS). In browsers, `await preloadPureUtilsWasm()` before first synchronous use; Node/Bun need no preload.
