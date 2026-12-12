# FolioFold 1.3.0

FolioFold 1.3.0 adds **Typeset Studio**, turning the application into a three-stage bookmaking suite: Typeset Studio → Imposition → Cover & Case Studio.

## Highlights

- **New Typeset Studio workspace** with a manuscript editor, live verso/recto spread, and typography/margin inspector.
- **EPUB, Markdown, and plain-text import** into an editable `BookManuscript`, including headings, emphasis, blockquotes, and scene breaks.
- **Structured front matter** for half-title, title page, copyright/edition page, dedication, and colophon.
- **Book-quality pagination** with shaping, embedded en-us hyphenation, justification, first-line indents, drop caps, scene ornaments, widow/orphan protection, recto chapter starts, running headers, folios, mirrored margins, and signature padding.
- **Bundled open-source book faces** — EB Garamond and Liberation Serif with regular, italic, bold, and bold-italic styles. Fonts, licenses, and the hyphenation dictionary travel inside the executable.
- **Vector interior PDF export** with real embedded Type0/CID fonts, ToUnicode maps, `MediaBox`/`TrimBox`, and document metadata.
- **In-memory Send to Imposition** handoff, with no temporary PDF file required.
- **Project files** (`*.folio`) persist the manuscript, front matter, colophon, typeset settings, cover metadata, and workspace.
- **Automatic Cover & Case sync** of title, subtitle, author, trim, leaf count, signature count, and spine thickness. Typeset sync uses the requested millimetre model: `(total_pages / 2) × paper_thickness_mm + swell_mm`.
- **Self-contained single-file builds** for Linux and static-CRT Windows. No external runtime asset folders are required.

## Compatibility

- Rust 1.95 or newer.
- Linux: X11 or Wayland with OpenGL.
- Windows: x86_64 MSVC, static CRT, no VC++ Redistributable.

## Downloads

- `FolioFold-1.3.0-x86_64.AppImage` — Linux x86_64.
- `FolioFold-1.3.0-x86_64.exe` — Windows x86_64, static CRT; no VC++ Redistributable required.

## Notes

- Cover & Case Studio layout and print-export behavior are unchanged apart from the automatic Typeset metadata/spine sync.
- Prisma Dock continues to update from the GitHub release and was not modified.
