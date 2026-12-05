# FolioFold 1.1.0

FolioFold 1.1.0 adds standalone per-signature PDF export for multi-signature bookbinding, and moves the project to the MIT License.

## New: Separate Signature PDF Export

- Added **Export Separate Signature PDFs** to the Output panel.
- Choose a folder with the native folder picker; FolioFold writes one imposed PDF per signature.
- Files use zero-padded signature indexes and logical book-page ranges:

```text
My_Book_sig_01_pp_1-16.pdf
My_Book_sig_02_pp_17-32.pdf
My_Book_sig_03_pp_33-40.pdf
```

- Filenames are sanitized for Linux and Windows compatibility, including control characters, reserved characters, trailing dots/spaces, and Windows device names.
- Existing files trigger a clear overwrite confirmation before anything is replaced.
- Each signature PDF keeps the same paper size, margins, gutter, creep compensation, fold/crop guides, and trailing blank-page padding as the combined book.
- Each document gets its own metadata title:

```text
My Book — Signature 03 of 03 (pp. 33–40)
```

- Separate signature export runs in the background and supports cancellation.

## Licensing

FolioFold is now released under the **MIT License**, copyright © 2026 Prisma Chill. The previous 1.0.0 release remains available under its original license.

## Downloads

- `FolioFold-1.1.0-x86_64.AppImage` — Linux x86_64.
- `FolioFold-1.1.0-x86_64.exe` — Windows x86_64, static CRT; no VC++ Redistributable required.
- `SHA256SUMS` — verify downloads with `sha256sum -c SHA256SUMS`.

## Verification

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test`
- Linux release build and AppImage smoke test
- Static-CRT Windows cross-build

## Known limitations

The existing limitations remain: encrypted source PDFs need to be unprotected first, source artwork is cropped to CropBox, annotations and optional-content state are not imposed, and Quarto/Octavo sheets remain independent folded sections. Always print a test signature before a full binder run.
