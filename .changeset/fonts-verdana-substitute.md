---
'@betteroffice/fonts': patch
'@betteroffice/docx': patch
'@betteroffice/rust-crates': patch
---

Verdana text without Verdana installed is now drawn with Liberation Sans instead of Montserrat, whose thin strokes made it look far lighter than Verdana. PDF exports also name instanced faces by their actual weight instead of the variable font's default instance.
