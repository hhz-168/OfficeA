# OfficeA

An open-source web office suite — Word (DOCX), Excel (XLSX), and PowerPoint
(PPTX) in the browser — with one goal: **document fidelity higher than
OnlyOffice**, measured against real Microsoft Office rendering.

OfficeA is a fork of [BetterOffice](https://github.com/openooxml/betteroffice)
(Apache-2.0), whose Rust/WASM OOXML-native engines we extend and gradually
rewrite further in Rust. JavaScript is kept to the thinnest possible glue for
DOM and IME; everything that can be Rust, is Rust.

## Status

Early development. All three formats are measured against OnlyOffice and
LibreOffice on public corpora; under the measurement conditions stated for
each format below, OfficeA currently leads OnlyOffice in Word and Excel
calculation on both development and holdout sets, and in Excel print and
PowerPoint on the development sets (their holdout results, disclosed
below, do not reproduce those two leads).

### Word (DOCX)

Measured on 101 public documents against Word for Mac oracle PDFs (numpy
SSIM at 150 dpi, per-page, missing pages score 0). Against OnlyOffice
(10.0.0) on the same corpus and pipeline, using the 88-document comparable
subset (the `with_comments` documents are excluded because OnlyOffice
cannot output Word's print-markup mode — scaled body with comment
balloons — so no like-for-like comparison exists for them; they are
reported separately, where OfficeA also leads):

| Engine | SSIM median | SSIM p10 | Page-count agreement |
|---|---|---|---|
| OfficeA (this fork) | **0.9205** | **0.767** | **95.5%** |
| OnlyOffice | 0.9095 | 0.645 | 87.5% |
| LibreOffice | 0.798 | 0.560 | 77.3% |

Paired per document (88-document subset), OfficeA wins 43, ties 6, and
loses 39 against OnlyOffice. On all 101 documents the median is 0.919 and
page-count agreement 93.1%. A 200-document holdout set that was never used
for development shows the same level (median 0.914), so the fixes
generalize rather than overfit the development set.

### Excel (XLSX)

Calculation correctness, measured on 100 public workbooks (98,741 formula
cells; volatile and external-link formulas excluded up front). Each
engine force-recalculates and its values are compared against the values
cached in the files (tolerance: exact, or absolute/relative error
≤ 1e-9). Note the cached values are the reference, not an Excel oracle
itself, so this measures recalculation-vs-cache agreement:

| Engine | Recalculation agreement |
|---|---|
| OfficeA (this fork) | **99.969%** |
| OnlyOffice | 99.957% |
| LibreOffice | 99.779% |

Paired per workbook, OfficeA wins 4, ties 95, and loses 1 against
OnlyOffice. (OnlyOffice's conversion API merely replays cached values, so
its engine was measured through Document Builder forced recalculation.)
Unedited parts are written back byte-identical (100% on this corpus).
Two later 100-workbook holdout sets that were not used for development
showed the same ordering: OfficeA 100.000% against OnlyOffice's 98.822%
(paired 5/95/0), then 99.760% against 99.733% — although on that second
set, under a looser 1e-6 tolerance band, OnlyOffice leads instead.

Print fidelity, measured on the 82 of those 100 workbooks that have a
Microsoft 365 on Windows oracle PDF (18 have none and are excluded, a
selection effect; SSIM at 150 dpi, missing pages score 0; the printed
values are the files' cached values). The claim basis is the
69-workbook uniform subset whose print settings OnlyOffice's conversion
API can express exactly (`ignorePrintArea=false` with each file's
scale/fit); 13 multi-sheet workbooks with differing per-sheet scale/fit
cannot be expressed through that API's single parameter set and are
reported separately (OfficeA median 0.790, paired 11/0/2 there):

| Engine | SSIM median | SSIM p10 | Page-count agreement |
|---|---|---|---|
| OfficeA (this fork) | **0.9207** | **0.6608** | **59/69** |
| OnlyOffice | 0.8917 | 0.6350 | 54/69 |
| LibreOffice | 0.8335 | 0.4652 | 48/69 |

Paired per workbook on the uniform subset, OfficeA wins 44, ties 6, and
loses 19 against OnlyOffice; on all 82 workbooks the median is 0.886
against OnlyOffice's 0.847 (paired 55/6/21). This print lead did not
reproduce as a dual (median + paired) lead on two later holdout sets
that were not used for development: on a 74-workbook uniform subset the
median was 0.8873 against OnlyOffice's 0.8879 (paired 47/7/20), and on
a second 75-workbook uniform subset 0.9013 against 0.9045 (paired
51/5/19). Caveat: the oracle is a
single Microsoft 365 on Windows build, and for 34 A4 workbooks its PDF
pages are Letter (paper substitution at generation time), so fit and
pagination comparisons carry that systematic difference.

### PowerPoint (PPTX)

Measured on 100 public presentations against Microsoft 365 PowerPoint on
Windows oracle PDFs (SSIM at 150 dpi, missing pages score 0; the corpus
is predominantly from one source, napierone, and contains no hidden
slides):

| Engine | SSIM median | SSIM p10 | Page-count agreement |
|---|---|---|---|
| OfficeA (this fork) | **0.9375** | **0.8760** | **100%** |
| OnlyOffice | 0.9370 | 0.7980 | 100% |
| LibreOffice | 0.8657 | 0.6955 | 97% |

Paired per document, OfficeA wins 50, ties 4, and loses 46 against
OnlyOffice. Datetime fields are evaluated as of the oracle render date
for scoring; OnlyOffice's scores reflect its own conversion date, which
is unknown, so the pairing carries that asymmetry.

A separate 100-presentation holdout set that was not used for
development did not reproduce the lead: on the 99 without hidden
slides, OnlyOffice's median was 0.9348 against this fork's 0.9320,
paired 39 wins, 3 ties, and 57 losses (same oracle, SSIM, and datetime
conditions; the one hidden-slide presentation is excluded because
OnlyOffice includes hidden slides). Fixes since that measurement were
developed against that holdout, so it no longer counts as unseen. A
second, freshly drawn 100-presentation holdout set also did not
reproduce the lead: on the 98 without hidden slides, OnlyOffice's
median was 0.9447 against this fork's 0.9397, paired 37 wins, 3 ties,
and 58 losses (same conditions). The PowerPoint lead above is therefore
a development-set result; it should not be read as generalising until a
fresh unseen set reproduces it.

Known limitations: the Word oracle is a single Word for Mac build
(Windows Word pagination may differ systematically); the public corpora
are Western-heavy, so CJK coverage is still thin; vertical text and
punctuation compression are not yet supported (East Asian punctuation
hanging is supported when the document enables `w:overflowPunct`).

## Principles

- **OOXML-native model.** No DOCX → HTML → DOCX conversion; layout is done by
  our own engine, and unmodified OPC parts are written back byte-identical.
- **Measured, not claimed.** Every fidelity fix is validated against
  Microsoft Office oracle PDFs with per-document regression checks (zero
  regressions allowed).
- **Rust first.** New features are implemented in Rust/WASM by default.
- **No silent loss.** Unknown markup is preserved as raw nodes with
  diagnostics.

## License

Apache-2.0, same as upstream BetterOffice. See [LICENSE](./LICENSE),
[NOTICE](./NOTICE), and [THIRD-PARTY-NOTICES.md](./THIRD-PARTY-NOTICES.md).
Bundled fonts are OFL-licensed substitutes; no Microsoft fonts are
redistributed.
