# FolioFold 1.3.2

FolioFold 1.3.2 adds optional cut, fold, and alignment marks to print-ready cover PDFs and improves live cover preview fidelity.

## Cover print marks

- Added **Include Trim & Score Marks**, defaulted on, to the Cover & Case export controls.
- Marks are vector `0.25 pt` lines in `#222222`, drawn only in the white sheet margin outside the printed bleed.
- Softcover marks include:
  - four corner crop pairs aligned to the finished trim edges
  - top and bottom spine score ticks at both spine edges
  - a shorter center spine alignment tick at the spine midpoint
- Hardcover marks include:
  - corner crop pairs aligned to the outer turn-in boundary
  - top and bottom hinge groove and spine strip ticks
  - 45° miter cut guides at `1.5 × board thickness` outside board corners
- Added a **Print PDF page** selector:
  - Cover size + mark margin (default)
  - US Letter portrait
  - US Legal portrait
- Portrait sheets auto-rotate the cover 90° when required. Mark and image transforms are computed in local cover coordinates first, then rotated together.
- Mark segments are clipped to the page `MediaBox`.
- Existing v1.3.1 projects load cleanly: `include_trim_marks` defaults to `true` and `print_sheet` defaults to `Cover size`.

## Live preview

- Added a **Trim marks** preview toggle to the blueprint canvas whenever export marks are enabled.
- Preview now shows the white mark margin around the cover.
- Cover background and spine background now use the actual artwork background color in both preview and exported raster.
- Spine-title preview now uses the same bundled Ubuntu Light face as the raster exporter.
- Removed preview-only panel color shading that did not exist in the exported print raster.

## Persistence and compatibility

- Added `include_trim_marks` and `print_sheet` to `CoverSettings` and `.folio` project files.
- Old project files deserialize with backward-compatible defaults.
- PNG export remains artwork-only.

## Verification

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test`
- Linux release build
- Static-CRT Windows `cargo-xwin` release build
