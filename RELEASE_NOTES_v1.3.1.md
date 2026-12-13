# FolioFold 1.3.1

FolioFold 1.3.1 fixes clipboard pasting across the application, preserves spacing around inline emphasis in imported EPUBs, and closes several project, pagination, and preview issues found during a codebase audit.

## Clipboard

- Enabled eframe's native `clipboard` feature, restoring egui-winit paste handling on Wayland, X11, and Windows.
- Added a shared clipboard helper with `arboard` as the primary provider.
- Added a Linux Wayland/X11 fallback through `wl-paste`, `xclip`, or `xsel` when `arboard` cannot read the clipboard.
- Added synthesized `egui::Event::Paste` support for Ctrl+V and Shift+Insert when the windowing backend misses the paste event.
- Added a **Paste** button to the Typeset editor toolbar that inserts at the active editor cursor or appends to the chapter.
- The existing B, I, and Scene break toolbar actions now reparse the chapter immediately so their Markdown changes appear in the spread without another edit.

## EPUB import

- Preserved boundary spaces around XHTML `<em>`, `<i>`, `<strong>`, and `<b>` runs.
- `stood <em>The Nightcap</em>` now becomes `stood *The Nightcap*`, not `stood*The Nightcap*`.
- Applied the same boundary-space normalization to Markdown import and generated chapter Markdown.

## Audit fixes

- Project files now persist the full `CoverSettings` set, cover artwork paths, spine-title padding, and imposition settings.
- Cover & Case edits now mark the project dirty; artwork selection and clearing do too.
- The final even-numbered verso page is reachable in the Typeset spread preview.
- Editing a chapter title now updates its Markdown heading, so later editor changes cannot silently revert the title.
- Pagination has a forced-line guard for tiny text areas and emits a warning instead of looping.
- Typeset re-pagination and the in-memory imposition handoff now run in background workers, keeping the UI responsive.
- Typeset cover sync respects the sync toggle and updates an auto-populated spine title while preserving hand-edited spine text.
- “New blank book” clears stale source and cover state; importing a manuscript clears the old project path to avoid accidental overwrite.
- Virtual in-memory sources use an absolute path for sensible export dialog locations.
- Project loading now reports interior PDF regeneration failures.
- Missing-glyph warnings are surfaced when text cannot be represented by the bundled fonts.
- Clipboard fallback timeouts were reduced to one second per helper.

## Verification

- `cargo check`, `cargo build`, `cargo clippy --all-targets -- -D warnings`, and the full test suite pass.
- Clipboard paste was exercised in single-line and multiline fields on CachyOS Wayland and X11.
- The static-CRT Windows target check passes with the Linux-only `wayland-data-control` feature scoped to Linux.
