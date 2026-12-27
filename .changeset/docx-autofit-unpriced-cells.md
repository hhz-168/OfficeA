---
'@betteroffice/docx-native': patch
---

Autofit tables in compatibilityMode 12 documents, or with `autofitToFirstFixedWidthCell` set, now let cells without a stated width widen their column, matching Word's older table autofit rules.
