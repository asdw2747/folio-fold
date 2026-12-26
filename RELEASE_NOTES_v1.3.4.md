# FolioFold v1.3.4 "Cyclops"

FolioFold v1.3.4 introduces Debian-style X-Men character release codenames, starting with **Cyclops** and leading up to **Wolverine** for v2.0.0.

## Release codename system

- `RELEASE_CODENAME` is now defined as `"Cyclops"` with the release roadmap documented in `src/version.rs`.
- `--version` and `-V` print `FolioFold v1.3.4 "Cyclops"` without starting the GUI.
- Release metadata is shared by the CLI, GUI version badge, changelog, and README.

## Clickable version pill

- The top-bar version pill now reads `v1.3.4 "Cyclops"` and is clickable.
- Hovering shows the current bookbinding + X-Men Easter egg quote.
- Clicking cycles through subtle release quotes, including `"Optic-blast precision for signature imposition and cover blueprints."` and `"Saving 'Wolverine' for v2.0.0!"`.
- Quote rotation is UI-only state: it does not mark the project dirty, save project files, or touch Typeset Studio undo history.

## Documentation

- Added `CHANGELOG.md` with the current release and codename roadmap.
- Updated `README.md` with the current release name, CLI version example, and release-codename section.
- Updated version metadata in `Cargo.toml`, `Cargo.lock`, and `THIRD_PARTY_NOTICES.md`.

## Verification

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test`
- CLI `--version` smoke check
- Live GUI header pill and tooltip check
