---
'@betteroffice/docx': minor
'@betteroffice/docx-react': minor
'@betteroffice/rust-crates': minor
---

Suggesting mode now tracks table column insertions and deletions as `cellIns`/`cellDel` revisions. `insertColumn` and `deleteColumn` accept an optional suggesting author; merge and split still refuse while suggesting.
