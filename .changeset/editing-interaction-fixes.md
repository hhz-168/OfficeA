---
'@betteroffice/docx-react': patch
'@betteroffice/docx-i18n': patch
---

`DocxEditor` now loads the pure-utils wasm itself instead of crashing when the host has not called `preloadPureUtilsWasm`. Adds Reject all beside Accept all, plus Ctrl/Cmd+P, Ctrl/Cmd+Shift+L and Ctrl/Cmd+M / Shift+M shortcuts.
