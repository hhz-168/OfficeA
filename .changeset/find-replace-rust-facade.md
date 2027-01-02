---
'@betteroffice/docx': minor
---

**Breaking:** find/replace utilities now run in Rust/WASM (`useRegex` execution and `scrollToMatch` stay JS). In browsers, `await preloadPureUtilsWasm()` before first synchronous use; Node/Bun need no preload.
