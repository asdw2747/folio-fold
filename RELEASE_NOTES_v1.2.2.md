# FolioFold 1.2.2

FolioFold 1.2.2 improves the readability of the Cover & Case Studio blueprint labels.

## Canvas improvements

- Replaced the pale BACK / SPINE / FRONT labels with high-contrast muted slate ink.
- Added the requested light-ink fallback for dark bookcloth/stock colors in Hardcover mode.
- BACK and FRONT labels now scale with the rendered panel width.
- Empty panels show a smaller panel-dimension subtitle; panel labels and subtitles disappear when artwork is loaded.
- Subtitles shrink to fit narrow panels instead of overflowing into adjacent panels.
- SPINE labels scale to fit wider spines and rotate 90° when the rendered spine is narrower than 36 px.
- The placeholder SPINE label is hidden when a spine title is present.
- Hardcover BACK / FRONT labels now use the drawn board-panel dimensions.
- Preview thumbnails no longer duplicate the full decoded RGBA buffer.

## Verification

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test`
- Linux release build
- Static-CRT Windows x86_64 build
- Live canvas screenshot check

## Downloads

- `FolioFold-1.2.2-x86_64.AppImage` — Linux x86_64.
- `FolioFold-1.2.2-x86_64.exe` — Windows x86_64, static CRT; no VC++ Redistributable required.
- `SHA256SUMS` — verify downloads with `sha256sum -c SHA256SUMS`.
