---
'@betteroffice/pptx': patch
'@betteroffice/docx': patch
'@betteroffice/xlsx': patch
'@betteroffice/vsdx': patch
'@betteroffice/rust-crates': patch
---

Poster-sized pages, slides, and ranges now render to PNG at a reduced scale that fits the surface caps instead of failing.
Chart category labels now turn when the axis states a rotation or when crowded labels would overlap, instead of always drawing flat.
