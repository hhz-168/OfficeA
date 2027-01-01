---
'@betteroffice/docx': patch
'@betteroffice/rust-crates': patch
---

DOCX paragraphs with `w:overflowPunct` now hang East Asian punctuation past the right margin instead of wrapping it with the preceding character. Opt-in per paragraph.
