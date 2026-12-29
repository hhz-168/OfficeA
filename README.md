# OfficeA

An open-source web office suite — Word (DOCX), Excel (XLSX), and PowerPoint
(PPTX) in the browser — with one goal: **document fidelity higher than
OnlyOffice**, measured against real Microsoft Word rendering.

OfficeA is a fork of [BetterOffice](https://github.com/openooxml/betteroffice)
(Apache-2.0), whose Rust/WASM OOXML-native engines we extend and gradually
rewrite further in Rust. JavaScript is kept to the thinnest possible glue for
DOM and IME; everything that can be Rust, is Rust.

## Status

Early development. The first milestone is Word/DOCX fidelity; Excel and
PowerPoint follow after Word validation.

Current DOCX fidelity, measured on 101 public documents against Word for Mac
oracle PDFs (150 dpi, per-page SSIM, missing pages score 0):

| Engine | SSIM median | SSIM p10 | Page-count agreement |
|---|---|---|---|
| OfficeA (this fork) | **0.904** | **0.715** | **91.1%** |
| LibreOffice | 0.795 | 0.565 | 74.3% |

Paired per document, OfficeA beats LibreOffice on 84 of 101 documents
(2 ties, 15 losses). A 200-document holdout set that was never used for
development shows the same level (median 0.908, 168 wins / 6 ties / 26
losses), so the fixes generalize rather than overfit the development set.

The OnlyOffice comparison on the same corpus and pipeline is in progress;
until it lands, we do not claim to be ahead of OnlyOffice yet.

Known limitations: the oracle is a single Word for Mac build (Windows Word
pagination may differ systematically); the public corpus is Western-heavy, so
CJK coverage is still thin; vertical text, punctuation hanging, and
punctuation compression are not yet supported.

## Principles

- **OOXML-native model.** No DOCX → HTML → DOCX conversion; layout is done by
  our own engine, and unmodified OPC parts are written back byte-identical.
- **Measured, not claimed.** Every fidelity fix is validated against Word
  oracle PDFs with per-document regression checks (zero regressions allowed).
- **Rust first.** New features are implemented in Rust/WASM by default.
- **No silent loss.** Unknown markup is preserved as raw nodes with
  diagnostics.

## License

Apache-2.0, same as upstream BetterOffice. See [LICENSE](./LICENSE),
[NOTICE](./NOTICE), and [THIRD-PARTY-NOTICES.md](./THIRD-PARTY-NOTICES.md).
Bundled fonts are OFL-licensed substitutes; no Microsoft fonts are
redistributed.
