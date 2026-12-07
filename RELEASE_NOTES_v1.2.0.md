# FolioFold 1.2.0

FolioFold 1.2.0 adds an integrated **Cover & Case Studio** alongside the existing text-block imposition workflow. The new mode calculates spine, board, hinge, turn-in, and full-wrap geometry from the loaded PDF or manual measurements, then produces 1:1 cutting templates and print-ready cover artwork.

## New: Cover & Case Studio

- Top-level **Text Block Imposition** / **Cover & Case Studio** switcher.
- Automatic sync of trimmed page width/height, physical sheet count, and signature count from the loaded PDF.
- Manual standalone entry when no PDF is loaded or sync is disabled.
- Paper-stock and sewing-swell calculator:
  - `20 lb short-grain` at `0.10 mm/sheet`.
  - `24 lb` at `0.12 mm/sheet`.
  - `28 lb` at `0.14 mm/sheet`.
  - Custom caliper.
  - Configurable swell percentage, default `8%`.
- **Cardstock Drawn-On Softcover**:
  - Exact full wrap width/height.
  - Optional trim bleed, default `3.0 mm`.
  - Two spine crease lines exactly `spine_width` apart.
- **Hardcover Case**:
  - Board presets `60 pt / 1.5 mm` and `80 pt / 2.0 mm`, plus custom.
  - Cover squares default `3.5 mm`.
  - Hinge gap default `7.0 mm`.
  - Bookcloth turn-in default `18.0 mm`.
  - Exact cut list for front board, back board, spine strip, and full cloth wrap.
  - Optional centred Gesso Paint Panel guide overlay.
- Live blueprint canvas with cut, score, hinge, turn-in, board, and gesso guides, plus millimetre dimension callouts.
- Front/back artwork placement and rotated spine-title typography.
  - PNG, JPG/JPEG, WebP, and `.jxl` through `jxl-oxide`.
  - Spine titles through `ab_glyph` and `epaint_default_fonts`.

## New: print exports

- **1:1 Cutting & Scoring Template PDF**:
  - Registration marks and cut corners.
  - Solid cut lines and dashed score/fold lines.
  - Board and turn-in placement guides.
  - Cut-dimension footer.
  - Automatic tiling across US Letter or US Tabloid when the flat case exceeds one sheet, with configurable margin and overlap.
- **Print-Ready Cover / Jacket PDF** at the exact flat cover dimensions.
- **300 DPI PNG** with a `pHYs` chunk of `11811 px/m`.
- Background rendering and atomic output replacement.

## Verification

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test`
- Linux release build and AppImage packaging
- Static-CRT Windows cross-build with `cargo xwin`

The test suite covers spine thickness math including 20 lb short-grain paper, softcover wrap and crease geometry, hardcover board/hinge/turn-in formulas, gesso-panel centring, template tiling and exact sheet sizes, print PDF dimensions, 300 DPI PNG dimensions and pHYs, and JPEG XL decoding.

## Downloads

- `FolioFold-1.2.0-x86_64.AppImage` — Linux x86_64.
- `FolioFold-1.2.0-x86_64.exe` — Windows x86_64, static CRT; no VC++ Redistributable required.
- `SHA256SUMS` — verify downloads with `sha256sum -c SHA256SUMS`.

## Notes

- Cover print output is RGB; convert to CMYK in the printer/RIP if required.
- Embedded ICC profiles and JPEG XL colour management are not applied to artwork.
- The Gesso Paint Panel is a guide only and is omitted from print artwork.
- Always print a test cover and template before cutting final stock.
