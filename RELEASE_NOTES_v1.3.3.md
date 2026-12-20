# FolioFold 1.3.3

FolioFold 1.3.3 adds measured physical text-block cover sizing, US Legal sheet presets, and adaptive trim-mark margins for tight print sheets.

## Measured Physical Text Block mode

- Added a segmented **Calculated / Preset** / **Measured Text Block** toggle at the top of the Cover & Case **Source & text block** card.
- Measured mode accepts post-trim **Measured width**, **Measured height**, and **Measured spine** in millimetres while bypassing leaves × caliper × swell calculations.
- PDF trim/sheet/signature sync is inactive while Measured mode is active so ruler measurements are not overwritten. Typeset title/author metadata still syncs.
- **Softcover measured mode** applies wrap allowances:
  - **Fore-edge wrap** defaults to `+1.5 mm` on each panel, adjustable from `0.0` to `3.0 mm`:
    `effective_panel_width = measured_width + fore_edge_allowance_mm`.
  - **Spine fold wrap** defaults to `+0.4 mm`, adjustable from `0.0` to `1.5 mm`:
    `effective_spine = measured_spine + spine_wrap_allowance_mm`.
- **Hardcover measured mode** uses the measured width, height, and spine directly:
  - board overhang uses the editable **Cover squares** setting;
  - spine strip width is `measured_spine + 2 × board_thickness_mm`.
- **Swap W / H** swaps the measured width and height in measured mode.
- The **Cover summary** reports both the **Measured Block** (`W × H × Spine`) and **Adjusted Wrap** dimensions, along with the effective panel/spine or board/spine-strip measurements.

## US Legal sheet presets

- Added **US Legal · portrait** (`215.9 × 355.6 mm`) and **US Legal · landscape** (`355.6 × 215.9 mm`) to both **Template sheet** and **Print PDF page** selectors.
- Added **US Letter · landscape** (`279.4 × 215.9 mm`) to the **Print PDF page** selector.
- The **Print PDF page** list now includes:
  - Cover size (+ mark margin)
  - US Letter · portrait
  - US Letter · landscape
  - US Legal · portrait
  - US Legal · landscape
- Existing automatic cover centering and 90° rotation apply to the new sheet orientations.

## Adaptive trim-mark margins

- Trim marks now check the available white margin around each cover edge after centering and rotation.
- Normal marks keep the `1.5 mm` inset and `5.0 mm` length (`3.0 mm` center ticks).
- When an edge has less than `MARK_INSET_MM + 1.0 mm` (`2.5 mm`) clearance, the mark inset shrinks down to `0.4 mm` outside the bleed and extends to the sheet edge.
- Edges with less than `1.0 mm` clearance omit marks rather than printing into the cover.
- Hardcover board-corner miter guides remain unchanged inside the turn-in.
- The Cover export panel shows a warning when marks are enabled and any edge has less than `3.0 mm` clearance, recommending US Legal · portrait or reduced bleed.
- The Cover & Case export locks the Print-Ready Cover PDF button and shows the layout error when the cover cannot fit the selected print sheet.
- The blueprint mark overlay uses the same rotation-aware per-edge margins as the PDF exporter.

## Persistence and compatibility

- Persisted measured mode, measured dimensions, wrap allowances, and the new sheet enum variants in `.folio` project files.
- Older v1.3.1/v1.3.2 projects deserialize with backward-compatible defaults:
  - Calculated mode
  - measured defaults `148.0 × 210.0 × 13.8 mm`
  - allowances `1.5 mm` fore-edge and `0.4 mm` spine fold
  - existing sheet selections preserved

## Verification

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test`
- Linux release build and AppImage
- Static-CRT Windows `cargo-xwin` release build
