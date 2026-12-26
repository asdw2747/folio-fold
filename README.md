# FolioFold

<p align="center"><img src="assets/icon.png" width="112" alt="FolioFold application icon"></p>

**Current release:** FolioFold v1.3.4 "Cyclops"

**FolioFold** is a native, cross-platform bookmaking suite for physical bindery work. Set a manuscript in **Typeset Studio**, send the shaped interior straight to **Imposition**, then carry its trim, page count, title metadata, and spine thickness into **Cover & Case Studio** — all in one desktop app.

Built in pure Rust with `eframe` / `egui`, `cosmic-text`, `lopdf`, `jxl-oxide`, and `ttf-parser`. Typeset text is shaped and measured once, then written as real embedded-font PDF text. Imposed source pages are embedded as Form XObjects rather than rasterized: text stays text, fonts stay embedded, vector artwork stays vector, and images are copied losslessly. No external PDF, image, or font tools are used.

The Linux and static-CRT Windows executables are single-file, self-contained binaries. Book fonts, the en-us hyphenation dictionary, and all runtime assets are compiled into the executable with `include_bytes!` and embedded crate features.

[GitHub repository and releases](https://github.com/asdw2747/folio-fold)

![FolioFold booklet preview](docs/screenshot.png)

*Text Block Imposition mode with front/back physical-sheet preview, fold guides, trim marks, duplex flip indicator, and live signature/sheet counts.*

![FolioFold Typeset Studio](docs/typeset-screenshot.png)

*Typeset Studio with a live verso/recto spread, shaped body text, front matter, chapter editor, typography inspector, and direct handoff to Imposition.*

## Features

### Typeset Studio

- **Three-stage workflow:** Typeset Studio → Imposition → Cover & Case Studio, with an in-memory interior handoff that does not require a temporary PDF file.
- **Import EPUB, Markdown, and plain text** into an editable `BookManuscript`. EPUB spine order, headings, paragraph structure, emphasis, blockquotes, and scene breaks are normalized into chapters and inline runs.
- **Built-in Markdown editor** with a chapter list, reorder/duplicate/delete controls, word count, and a formatting toolbar.
- **Structured front matter**: optional half-title, full title page with three presets, copyright/edition page, dedication, and a customizable colophon.
- **Professional text setting**:
  - bundled EB Garamond and Liberation Serif faces with regular, italic, bold, and bold-italic styles;
  - shaping and measurement through `cosmic-text`;
  - embedded en-us Knuth–Liang hyphenation;
  - justified lines with safe word-space limits;
  - first-line indents and suppression after chapter titles and scene ornaments;
  - optional two- or three-line drop caps;
  - scene-break ornaments;
  - widow/orphan protection;
  - continuous, new-page, or recto chapter starts;
  - mirrored inside/outside margins;
  - running headers and folios with `{title}`, `{author}`, `{chapter}`, and `{page}` tokens;
  - signature-aware padding to whole signatures and blank flyleaves.
- **Live verso/recto spread** with exact shaped text, trim/margin/baseline guides, signature badges, page navigation, zoom/pan, and fit reset.
- **Vector interior PDF export** with a `MediaBox` and `TrimBox` at the selected trim size, embedded Type0/CID fonts, ToUnicode maps, and document metadata.
- **Project files** (`*.folio`) persist the manuscript, front matter, colophon, typeset settings, full Cover & Case settings, cover artwork paths, imposition settings, and active workspace.
- **Automatic Cover & Case sync** of title, subtitle, author, trim size, leaf count, signature count, and a millimetre spine model: `(total_pages / 2) × paper_thickness_mm + swell_mm`.

### Imposition modes

- **Booklet / saddle stitch** — one nested signature, 2-up duplex, padded to a multiple of four pages.
- **Multi-signature signatures** — Smyth-sewn or casebound blocks from `2` to `16` leaves (`4–32` pages), with 14 leaves / 28 pages included as a standard preset and custom even-leaf sizes up to 32 leaves / 64 pages. Each signature is imposed independently, and the final signature is padded with blank flyleaves.
- **Quarto** — 4 pages per sheet side, 2×2 grid, top row rotated 180° head-to-head, folded twice.
- **Octavo** — 8 pages per sheet side, 4×2 grid, top row rotated 180° head-to-head, folded three times.

### Cover & Case Studio

- Three-stage **Typeset Studio / Imposition / Cover & Case Studio** switcher. The text-block plan and separate-signature export workflow stay intact.
- **Automatic Typeset sync** of title, subtitle, author, trim, leaf count, signature count, and spine thickness, plus automatic PDF sync for external interiors.
- **Automatic PDF sync** of trimmed page width/height, leaf count, and signature count, with manual standalone entry when no PDF is loaded or sync is disabled.
- **Measured Physical Text Block mode** (post-trim): segmented **Calculated / Preset** and **Measured Text Block** modes at the top of the source card. Enter measured width, height, and spine directly to bypass leaves × caliper × swell calculations.
  - Softcover measured mode applies editable wrap allowances: default `+1.5 mm` fore-edge allowance to each panel (`0.0–3.0 mm`) and default `+0.4 mm` spine-fold allowance to the measured spine (`0.0–1.5 mm`).
  - Hardcover measured mode uses the measured block directly with the editable **Cover squares** overhang and spine strip `measured_spine + 2 × board_thickness_mm`.
  - The cover summary reports both the **Measured Block** and **Adjusted Wrap** dimensions.
- **Paper stock and sewing swell calculator**:
  - `20 lb short-grain` preset at `0.10 mm/sheet`.
  - `24 lb` at `0.12 mm/sheet`, `28 lb` at `0.14 mm/sheet`, and custom caliper.
  - Standalone percentage swell, default `8%`.
  - Typeset-synced millimetre swell: `leaves × caliper + swell_mm`.
  - Exact spine width for either model (bypassed while Measured Text Block mode is active).
- **Cardstock Drawn-On Softcover**:
  - Exact full-wrap width and height.
  - Optional trim bleed, default `3.0 mm`.
  - Two spine crease lines exactly one `spine_width` apart.
  - Back, spine, and front trim panels.
- **Hardcover Case**:
  - Board presets `60 pt / 1.5 mm` and `80 pt / 2.0 mm`, plus custom.
  - Cover overhang/squares default `3.5 mm`.
  - Hinge gap default `7.0 mm`.
  - Bookcloth turn-in default `18.0 mm`.
  - Exact cut list for front board, back board, spine strip, and full cloth wrap.
  - Formula: `board_width = trim_width + squares - hinge_gap - board_thickness`; `spine_strip_width = spine + 2 × board_thickness`; `cloth_width = 2 × board_width + 2 × hinge_gap + spine_strip_width + 2 × turn_in`.
  - Optional centred **Gesso Paint Panel** guide overlay.
- **Interactive blueprint canvas**:
  - Live scaled flat cover with cut lines, score/crease lines, hinge grooves, turn-in corners, board outlines, and gesso guide.
  - Millimetre dimension callouts, zoom/pan, and fit reset.
  - Front/back cover art with live placement preview.
  - Rotated spine title preview with size, colour, direction, and alignment controls.
- **Artwork support**:
  - PNG, JPG/JPEG, WebP, and JPEG XL (`.jxl`) through pure-Rust `jxl-oxide`.
  - Spine titles rasterized with `ab_glyph` and the bundled `epaint_default_fonts` Ubuntu Light face.
- **Print exports**:
  - **1:1 Cutting & Scoring Template PDF** with registration marks, solid cut lines, dashed score/fold lines, border guides, and a cut-dimension footer.
  - Automatic tiling across US Letter, US Legal, or US Tabloid sheets in portrait or landscape, with configurable margin and overlap, when the unfolded case is larger than one sheet.
  - **Print-Ready Cover / Jacket PDF** at the flat cover size plus mark margin, or placed on US Letter or US Legal sheets in portrait or landscape with automatic 90° rotation.
  - Optional **Trim & Score Marks** in the white margin outside the bleed: corner crop pairs, spine score ticks, center spine alignment ticks, hardcover hinge/spine ticks, and 45° board-corner miter guides. Marks adapt per edge to tight sheet margins (shortening inset down to `0.4 mm` or hiding ticks when no white margin remains) and the export panel warns when clearance is below `3.0 mm`.
  - **300 DPI PNG** with a `pHYs` chunk of `11811 px/m`, suitable for direct cardstock or cover-wrap printing.
  - Atomic output replacement and background cover rendering.

### Real binder geometry

- Paper presets: US Letter, US Legal, US Tabloid, A4, A3, A5, B5.
- Landscape/portrait orientation and custom width × height in millimetres or inches.
- Fit-to-slot scaling with preserved aspect ratio, or 100% exact placement.
- Adjustable outer margins and inner spine gutter.
- Progressive creep compensation from `0.00` to `0.50 mm` per folded sheet, nudging inner folios toward the spine.
- Optional center-fold dashed lines, corner crop/trim marks, and subtle signature/sheet sequence labels (`Sig 01 / Sheet 02`).

### Duplex orientation

- **Tumble / short-edge** — back-side pages stay in their logical orientation. Recommended default for landscape 2-up.
- **Standard / long-edge** — every back-side page is additionally rotated 180° so common long-edge duplex printers stay registered.
- A duplex flip glyph in the preview shows which edge the sheet is turned over on.

### Interactive preview

- Drag-and-drop PDF loading, plus an **Open PDF** dialog and optional startup path.
- Source page count, source page dimensions, PDF version, signature count, physical-sheet count, and padded blank count.
- Front and back sheets side by side, or a single-side view.
- Signature jump selector and `‹ Prev Sheet` / `Next Sheet ›` navigation.
- Exact page numbers, blank flyleaf markers, 180° rotation badges, orientation arrows, fold lines, trim boxes, and crop marks.
- Click a page to inspect its trim size, scale, rotation, and creep shift.
- Wheel zoom, drag-to-pan, and Fit reset.

### Output

- One-click vector **Export Imposed PDF**, with a cancellable build and atomic file replacement.
- Optional **Export Separate Signature PDFs** writes one standalone imposed PDF per signature into a chosen folder, with zero-padded signature names, logical page ranges, overwrite confirmation, and per-signature document metadata.
- Optional additional `<name>-fronts.pdf` and `<name>-backs.pdf` files for manual single-sided duplex printing.
- One output PDF page per physical sheet side, ordered front/back, front/back.
- Full sheet MediaBox, standard Helvetica sequence micro-labels, and no rasterization.

## Page-order matrices

### Nested 2-up signatures

For a signature of `N` pages and sheet index `j` (zero-based):

```text
Front: [N - 2j, 1 + 2j]
Back:  [2 + 2j, N - 1 - 2j]
```

An eight-page signature produces:

```text
Sheet 1 front: 8 | 1      Sheet 1 back: 2 | 7
Sheet 2 front: 6 | 3      Sheet 2 back: 4 | 5
```

Multi-signature mode applies the same formula independently inside each consecutive block. Page numbers in the preview and output are absolute book pages; blanks beyond the source page count are flyleaves.

### Quarto (4 pages per side)

`↻` means 180° rotation.

```text
Front                 Back
5↻     4↻             3↻     6↻
8      1              2      7
```

Each physical sheet carries 8 book pages. A final quarto sheet is padded to 8 pages.

### Octavo (8 pages per side)

```text
Front                                   Back
5↻   12↻    9↻    8↻                     7↻   10↻   11↻    6↻
4    13     16     1                     2    15    14     3
```

Each physical sheet carries 16 book pages. A final octavo sheet is padded to 16 pages.

## Release codenames

FolioFold uses Debian-style X-Men character release codenames, starting with **Cyclops** for v1.3.4 and leading up to **Wolverine** for v2.0.0.

```bash
./target/release/folio-fold --version
# FolioFold v1.3.4 "Cyclops"
```

In the GUI, the clickable version pill in the header shows `v1.3.4 "Cyclops"`. Hovering reveals a bookbinding + X-Men Easter egg quote, and clicking cycles to the next quote. Quote rotation is transient UI state and does not mark a project dirty or affect Typeset Studio undo history.

See [CHANGELOG.md](CHANGELOG.md) for the release history and codename table.

## Build

### Requirements

- Rust 1.95 or newer (required by egui 0.37).
- Linux: an X11 or Wayland session with OpenGL (XWayland works).
- Windows: MSVC target; the repository enables static CRT linking so the executable runs without the VC++ Redistributable.
- No external PDF utilities are required at runtime.

### Linux release

```bash
cargo build --release
./target/release/folio-fold
./target/release/folio-fold --version
```

### Linux AppImage

Install `appimagetool`, then build the AppImage from the release binary:

```bash
cargo build --release
./scripts/build-appimage.sh
```

The result is:

```text
dist/FolioFold-1.3.4-x86_64.AppImage
```

The AppImage bundles the executable, desktop entry, application icon, license, third-party notices, and license texts. It requires a Linux system with X11 or Wayland plus OpenGL, and the glibc version of the build host.

### Static-CRT Windows x86_64 cross-build

`.cargo/config.toml` contains:

```toml
[target.x86_64-pc-windows-msvc]
rustflags = ["-C", "target-feature=+crt-static"]
```

Install the target and `cargo-xwin`, then build:

```bash
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin
RUSTFLAGS="-C target-feature=+crt-static" \
  cargo xwin build --release --target x86_64-pc-windows-msvc
```

The executable is written to:

```text
target/x86_64-pc-windows-msvc/release/folio-fold.exe
```

The Windows build embeds the FolioFold application icon and version metadata as a PE resource via `winresource`. On Linux that requires `llvm-rc` on `PATH` (normally installed with LLVM); on Windows it uses the Windows SDK `rc.exe`.

## Usage

### Typeset Studio workflow

1. Start in **Typeset Studio** and choose **Import EPUB**, **Import MD / TXT**, or **New blank book**.
2. Edit the book metadata, front matter, colophon, and chapter Markdown. Changes re-paginate automatically after a short debounce.
3. Tune the trim, mirrored margins, typeface, size, leading, justification, hyphenation, drop caps, scene ornament, chapter starts, headers, and signature padding in the inspector.
4. Review the live verso/recto spread and the signature badges.
5. Press **Send to Imposition** for an in-memory handoff, or **Export Interior PDF** for a standalone vector interior.
6. Continue through **Imposition** and **Cover & Case Studio**; the cover receives the typeset metadata and spine calculation automatically.

### Imposition workflow

1. Drop a PDF onto the window or press **Open PDF**.
2. Pick a binding mode. `Booklet` and `Signatures` use 2-up duplex; `Quarto` and `Octavo` use folded-sheet grids.
3. For **Signatures** mode, set **Leaves / signature** (for example, `8 leaves · 16 pages`). Presets run from 2 to 16 leaves; choose **Custom…** for other even leaf counts up to 32 leaves. Booklet mode always uses one signature.
4. Choose the paper stock and orientation. Custom width/height can be entered in mm or inches.
5. Choose **Fit to slot** for safe margins or **100% exact** for original-size placement.
6. Set the outer margin, spine gutter, and creep. Creep applies to nested 2-up signatures.
7. Choose **Tumble** for short-edge duplex or **Standard** for long-edge duplex.
8. Navigate the sheet preview and click pages to verify order, rotation, trim size, and creep.
9. Press **Export Imposed PDF**. Optionally enable separate front/back files.

### Cover & Case Studio workflow

1. Load the interior PDF; the cover studio automatically reads the trimmed page size, sheet count, and signature count. Disable **Sync from PDF** to enter a standalone size, or switch to **Measured Text Block** to enter post-trim physical width, height, and spine dimensions with softcover wrap allowances.
2. In Calculated mode, choose the paper stock or enter a measured caliper, then set the sewing swell. Measured mode bypasses this formula.
3. Choose **Cardstock Drawn-On Softcover** or **Hardcover Case** and adjust bleed, board, squares, hinge, turn-in, and gesso settings.
4. Load front/back artwork and set the spine title, direction, alignment, and colour.
5. Verify the blueprint dimensions against a test print.
6. Export the **Cutting & Scoring Template PDF** for cutting and scoring guides. If the flat cover does not fit one sheet, FolioFold tiles it at 1:1 across Letter, Legal, or Tabloid pages with registration marks and overlap.
7. Export the **Print-Ready Cover PDF** or **300 DPI PNG** for the final cardstock or bookcloth print.

### Print check

Always print one test sheet before a full run. Hold it up to a light to verify front/back registration, then fold and trim a blank mock-up. Printer duplex settings and paper feed orientation vary by model; the preview tells you what FolioFold has written, not what your printer driver will do with it.

## Development utilities

Generate a vector sample PDF and exercise the engine without the GUI:

```bash
cargo run --example make_sample -- sample.pdf 24
cargo run --example impose -- sample.pdf imposed.pdf booklet short
cargo run --example impose -- sample.pdf imposed.pdf octavo long
cargo run --example cover -- /tmp/folio-cover hardcover
```

## Verification

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
RUSTFLAGS="-C target-feature=+crt-static" \
  cargo xwin build --release --target x86_64-pc-windows-msvc
```

The test suite covers:

- saddle-stitch page order for 4, 8, and padded booklets
- multi-signature blocks at 8 and 16 pages, including absolute page offsets, leaf/page conversions, 14-leaf presets, custom 36-page signatures, and blank padding
- quarto and octavo page coverage and head-to-head rotation matrices
- duplex short-/long-edge rotation composition
- progressive creep direction and per-sheet shift math
- paper presets, orientation swapping, mm/in conversion, fit vs exact scaling
- exact-scale overflow warnings across Booklet, Signatures, Quarto, and Octavo
- 0/90/180/270 source-page normalization matrices
- CropBox offsets, UserUnit scaling, mixed page sizes, and inherited page-tree attributes
- placement matrices for upright and 180° page content
- end-to-end synthetic PDF imposition through `lopdf`, verifying valid output structure, exact output page counts, Form XObject preservation, image XObject preservation, page-label coverage, source-change warnings, cancellation, and separate front/back files
- source/front/back path collision rejection before any output is written
- cover spine math for 20 lb short-grain, 24 lb, 28 lb, and custom calipers, including sewing swell
- measured text block softcover wrap-allowance math and hardcover board/spine-strip geometry, including formula bypass
- softcover full-wrap dimensions, dual crease placement, and bleed/no-bleed variants
- hardcover board, spine-strip, hinge, squares, turn-in, and full-cloth dimensions
- centred gesso panel geometry and invalid board/spine validation
- 1:1 template PDF tiling across Letter/Legal/Tabloid pages, exact sheet MediaBox sizes, and registration/cut-list content
- US Legal print-sheet portrait/landscape layout, automatic 90° rotation, and rotation-aware edge margins
- print PDF page dimensions, embedded raster dimensions, and adaptive trim-mark inset clamping/shortening
- backward-compatible `.folio` cover-settings deserialization plus measured-mode and US Legal preset round trips
- 300 DPI PNG pixel dimensions and `pHYs` = `11811` px/m
- JPEG XL decoding through `jxl-oxide`, including a committed `.jxl` fixture; PNG/JPEG/WebP share the same `image` decode path
- JPEG EXIF orientation, oversized/empty image rejection, and cover-art limits
- compact template margins and small-margin output generation
- cover blueprint panel-label sizing, spine-label rotation threshold, and dark-stock ink fallback

## Notes and limitations

- Encrypted PDFs must have their password protection removed before imposition.
- Source pages are cropped to their CropBox when present, otherwise their MediaBox. Source `/BleedBox` and `/TrimBox` are not preserved.
- Annotations, links, form fields, page-level optional-content state, and catalog `/OCProperties` are not imposed; only page content and its resource graph are embedded.
- Catalog `/OutputIntents` and ICC output intents are not copied. Embedded image, font, and colour-space resources retain their own profiles.
- The output sheets have a full-sheet MediaBox and printed crop marks, not individual per-page `/TrimBox` entries.
- The preview is a structural page-number preview, not a rasterized content thumbnail. The exported PDF contains the original vector page content.
- Quarto and Octavo treat each physical sheet as an independent 8- or 16-page section. Multiple sections are not nested into a larger signature.
- `100% exact` can overflow a slot intentionally; FolioFold displays a warning in the layout panel and export report. Choose **Fit to slot** for a guaranteed fit.
- If the source PDF changes after loading, FolioFold warns in the export report. Reload it to refresh the preview.
- Export output is written through a temporary file and atomically replaced on success. Cancelling stops between completed output files; completed files are kept and no partially written file is left behind.
- Cover artwork is decoded to RGB for printing. Embedded ICC profiles and JPEG XL colour management are not applied; check critical colour proofs against the target printer.
- The Gesso Paint Panel is a placement guide only. It appears on the blueprint and cutting template, never in the print-ready artwork.
- Cover print PDFs use an RGB colour space. Convert to CMYK in the printer or RIP if required.
- The cutting template uses a configurable overlap (default `10 mm`) and registration marks; align tiles before taping or cutting.
- Spine titles use the bundled Ubuntu Light face. Characters outside that font's coverage may not render.

## License

FolioFold is released under the [MIT License](LICENSE), copyright © 2026 Prisma Chill. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for Rust crates, embedded font licenses, and full third-party license texts in [`LICENSES/`](LICENSES/).
