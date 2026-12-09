# FolioFold 1.2.1

FolioFold 1.2.1 is a correctness and safety update for the Cover & Case Studio and the existing imposition exports.

## Fixes

- **Prevented source-PDF overwrite in separate front/back export.** The generated `<name>-fronts.pdf` and `<name>-backs.pdf` paths are now checked against the source PDF before writing. Matching paths are rejected.
- **Added overwrite confirmation for existing front/back PDFs** in the imposition export flow.
- **Improved path comparison** using canonical paths where available and case-insensitive comparison on Windows.
- **Moved the template header/footer into the page margins** so they no longer overlap the cover.
- **Removed clipped template corner ticks**; the full-wrap cut outline and page-corner registration marks are now the alignment references, keeping the margins free for the header/footer.
- **Fitted or omitted narrow-spine labels** so they no longer run across the boards.
- **Scaled registration marks** to fit small template margins.
- **Limited template tiling to a safe page count** and validated template margin/overlap values.
- **Preflighted the print PDF page size** before rendering the 300 DPI raster, and removed an unnecessary large raster copy.
- **Hardened cover artwork loading**:
  - File-size, dimension, pixel, and allocation limits before decoding.
  - JPEG/WebP EXIF orientation is applied.
  - Preview thumbnails are generated on the worker thread instead of the UI thread.
- **Matched the spine-title preview to print fitting**, so long titles no longer look clipped only to shrink in the export.
- **Clearing artwork now cancels an in-flight image load** rather than letting the image reappear.
- **Swapping trim dimensions disables PDF sync** so the manual orientation change is not silently reverted.
- **Cover export path checks** now use the source PDF and conflict detection in the UI/state layer.
- **Template export buttons are disabled when tiling is invalid** instead of failing after the save dialog.
- **Updated the cancellation message** to state that completed output files are kept.
- **Removed the dashed overlay on the hardcover canvas cut line**; turn-in corners are now shown as corner miters.
- **Updated locked `serde`/`pin-project-lite` versions** that were yanked.

## Verification

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test`
- Linux release build
- Static-CRT Windows cross-build
- Template/print/PNG export smoke checks

## Downloads

- `FolioFold-1.2.1-x86_64.AppImage` — Linux x86_64.
- `FolioFold-1.2.1-x86_64.exe` — Windows x86_64, static CRT; no VC++ Redistributable required.
- `SHA256SUMS` — verify downloads with `sha256sum -c SHA256SUMS`.
