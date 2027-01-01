---
'@betteroffice/rust-crates': minor
---

**Breaking:** `worksheet_print_ranges` in `betteroffice-xlsx-render` takes the workbook `Stylesheet`. Default print extents now end at the last printable cell, and empty worksheets print no pages.
