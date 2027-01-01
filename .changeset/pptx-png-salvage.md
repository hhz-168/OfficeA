---
'@betteroffice/rust-crates': patch
---

Slide rendering now salvages damaged PNG pictures (bad checksums or a corrupt stream) instead of skipping them, matching PowerPoint's tolerant rendering.
