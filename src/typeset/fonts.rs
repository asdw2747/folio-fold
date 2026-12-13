//! Bundled book faces, metrics, and font-system plumbing.
//!
//! Every face used by the paginator and the PDF writer is compiled into the
//! executable with `include_bytes!`. The layout engine is built from a font
//! database containing only these faces, so pagination and print output are
//! deterministic and do not depend on fonts installed on the host.

use std::sync::Arc;

use cosmic_text::{fontdb, FontSystem};
use eframe::egui;

use super::BookFont;

const EB_GARAMOND_REGULAR: &[u8] = include_bytes!("../../assets/fonts/EBGaramond-Regular.ttf");
const EB_GARAMOND_ITALIC: &[u8] = include_bytes!("../../assets/fonts/EBGaramond-Italic.ttf");
const EB_GARAMOND_BOLD: &[u8] = include_bytes!("../../assets/fonts/EBGaramond-Bold.ttf");
const EB_GARAMOND_BOLD_ITALIC: &[u8] =
    include_bytes!("../../assets/fonts/EBGaramond-BoldItalic.ttf");
const LIBERATION_REGULAR: &[u8] = include_bytes!("../../assets/fonts/LiberationSerif-Regular.ttf");
const LIBERATION_ITALIC: &[u8] = include_bytes!("../../assets/fonts/LiberationSerif-Italic.ttf");
const LIBERATION_BOLD: &[u8] = include_bytes!("../../assets/fonts/LiberationSerif-Bold.ttf");
const LIBERATION_BOLD_ITALIC: &[u8] =
    include_bytes!("../../assets/fonts/LiberationSerif-BoldItalic.ttf");

/// License texts travel inside the binary alongside the faces they cover.
pub const EB_GARAMOND_LICENSE: &[u8] = include_bytes!("../../assets/fonts/OFL-EBGaramond.txt");
pub const LIBERATION_LICENSE: &[u8] = include_bytes!("../../assets/fonts/OFL-LiberationSerif.txt");

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FaceId {
    EbGaramondRegular,
    EbGaramondItalic,
    EbGaramondBold,
    EbGaramondBoldItalic,
    LiberationRegular,
    LiberationItalic,
    LiberationBold,
    LiberationBoldItalic,
}

impl FaceId {
    pub const ALL: [Self; 8] = [
        Self::EbGaramondRegular,
        Self::EbGaramondItalic,
        Self::EbGaramondBold,
        Self::EbGaramondBoldItalic,
        Self::LiberationRegular,
        Self::LiberationItalic,
        Self::LiberationBold,
        Self::LiberationBoldItalic,
    ];

    pub const fn family(self) -> BookFont {
        match self {
            Self::EbGaramondRegular
            | Self::EbGaramondItalic
            | Self::EbGaramondBold
            | Self::EbGaramondBoldItalic => BookFont::EBGaramond,
            Self::LiberationRegular
            | Self::LiberationItalic
            | Self::LiberationBold
            | Self::LiberationBoldItalic => BookFont::LiberationSerif,
        }
    }

    pub const fn italic(self) -> bool {
        matches!(
            self,
            Self::EbGaramondItalic
                | Self::EbGaramondBoldItalic
                | Self::LiberationItalic
                | Self::LiberationBoldItalic
        )
    }

    pub const fn bold(self) -> bool {
        matches!(
            self,
            Self::EbGaramondBold
                | Self::EbGaramondBoldItalic
                | Self::LiberationBold
                | Self::LiberationBoldItalic
        )
    }

    pub const fn bytes(self) -> &'static [u8] {
        match self {
            Self::EbGaramondRegular => EB_GARAMOND_REGULAR,
            Self::EbGaramondItalic => EB_GARAMOND_ITALIC,
            Self::EbGaramondBold => EB_GARAMOND_BOLD,
            Self::EbGaramondBoldItalic => EB_GARAMOND_BOLD_ITALIC,
            Self::LiberationRegular => LIBERATION_REGULAR,
            Self::LiberationItalic => LIBERATION_ITALIC,
            Self::LiberationBold => LIBERATION_BOLD,
            Self::LiberationBoldItalic => LIBERATION_BOLD_ITALIC,
        }
    }

    pub const fn postscript_name(self) -> &'static str {
        match self {
            Self::EbGaramondRegular => "EBGaramond-Regular",
            Self::EbGaramondItalic => "EBGaramond-Italic",
            Self::EbGaramondBold => "EBGaramond-Bold",
            Self::EbGaramondBoldItalic => "EBGaramond-BoldItalic",
            Self::LiberationRegular => "LiberationSerif-Regular",
            Self::LiberationItalic => "LiberationSerif-Italic",
            Self::LiberationBold => "LiberationSerif-Bold",
            Self::LiberationBoldItalic => "LiberationSerif-BoldItalic",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::EbGaramondRegular => "EB Garamond",
            Self::EbGaramondItalic => "EB Garamond Italic",
            Self::EbGaramondBold => "EB Garamond Bold",
            Self::EbGaramondBoldItalic => "EB Garamond Bold Italic",
            Self::LiberationRegular => "Liberation Serif",
            Self::LiberationItalic => "Liberation Serif Italic",
            Self::LiberationBold => "Liberation Serif Bold",
            Self::LiberationBoldItalic => "Liberation Serif Bold Italic",
        }
    }

    pub const fn egui_family_name(self) -> &'static str {
        self.label()
    }

    pub fn egui_family(self) -> egui::FontFamily {
        egui::FontFamily::Name(self.egui_family_name().into())
    }

    pub const fn for_family(family: BookFont, bold: bool, italic: bool) -> Self {
        match (family, bold, italic) {
            (BookFont::EBGaramond, false, false) => Self::EbGaramondRegular,
            (BookFont::EBGaramond, false, true) => Self::EbGaramondItalic,
            (BookFont::EBGaramond, true, false) => Self::EbGaramondBold,
            (BookFont::EBGaramond, true, true) => Self::EbGaramondBoldItalic,
            (BookFont::LiberationSerif, false, false) => Self::LiberationRegular,
            (BookFont::LiberationSerif, false, true) => Self::LiberationItalic,
            (BookFont::LiberationSerif, true, false) => Self::LiberationBold,
            (BookFont::LiberationSerif, true, true) => Self::LiberationBoldItalic,
        }
    }

    fn fontdb_source(self) -> fontdb::Source {
        fontdb::Source::Binary(Arc::new(self.bytes().to_vec()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceMetrics {
    pub units_per_em: f64,
    pub ascender: f64,
    pub descender: f64,
    pub line_gap: f64,
    pub cap_height: f64,
    pub bbox: [f64; 4],
    pub italic_angle: f64,
}

impl Default for FaceMetrics {
    fn default() -> Self {
        Self {
            units_per_em: 1000.0,
            ascender: 800.0,
            descender: -200.0,
            line_gap: 0.0,
            cap_height: 700.0,
            bbox: [-200.0, -250.0, 1200.0, 950.0],
            italic_angle: 0.0,
        }
    }
}

pub fn parse_face(face: FaceId) -> ttf_parser::Face<'static> {
    ttf_parser::Face::parse(face.bytes(), 0).expect("bundled book font must parse")
}

pub fn metrics(face: FaceId) -> FaceMetrics {
    let parsed = parse_face(face);
    let units = f64::from(parsed.units_per_em());
    let bbox = parsed.global_bounding_box();
    let italic_angle = parsed.italic_angle();
    FaceMetrics {
        units_per_em: units,
        ascender: f64::from(parsed.ascender()),
        descender: f64::from(parsed.descender()),
        line_gap: f64::from(parsed.line_gap()),
        cap_height: f64::from(
            parsed
                .capital_height()
                .unwrap_or((parsed.ascender() as f32 * 0.7) as i16),
        ),
        bbox: [
            f64::from(bbox.x_min),
            f64::from(bbox.y_min),
            f64::from(bbox.x_max),
            f64::from(bbox.y_max),
        ],
        italic_angle: f64::from(italic_angle),
    }
}

pub fn glyph_id(face: FaceId, character: char) -> Option<u16> {
    parse_face(face).glyph_index(character).map(|glyph| glyph.0)
}

/// Horizontal advance in 1000-unit text space.
pub fn advance_1000(face: FaceId, glyph: u16) -> f64 {
    let parsed = parse_face(face);
    let units = f64::from(parsed.units_per_em());
    parsed
        .glyph_hor_advance(ttf_parser::GlyphId(glyph))
        .map(|advance| f64::from(advance) * 1000.0 / units)
        .unwrap_or(500.0)
}

/// Horizontal advance in points at `size_pt`.
pub fn advance_pt(face: FaceId, glyph: u16, size_pt: f64) -> f64 {
    advance_1000(face, glyph) * size_pt / 1000.0
}

pub fn font_system() -> FontSystem {
    let mut db = fontdb::Database::new();
    for face in FaceId::ALL {
        db.load_font_source(face.fontdb_source());
    }
    db.set_serif_family("Liberation Serif");
    db.set_sans_serif_family("Liberation Serif");
    db.set_monospace_family("Liberation Serif");
    FontSystem::new_with_locale_and_db("en-US".to_string(), db)
}

pub fn face_for_font_id(db: &fontdb::Database, id: fontdb::ID) -> Option<FaceId> {
    let info = db.face(id)?;
    let mut family = BookFont::EBGaramond;
    let mut found = false;
    for (name, _) in &info.families {
        if name.eq_ignore_ascii_case("EB Garamond") {
            family = BookFont::EBGaramond;
            found = true;
            break;
        }
        if name.eq_ignore_ascii_case("Liberation Serif") {
            family = BookFont::LiberationSerif;
            found = true;
            break;
        }
    }
    if !found {
        return None;
    }
    let bold = info.weight.0 >= 600;
    let italic = matches!(info.style, fontdb::Style::Italic | fontdb::Style::Oblique);
    Some(FaceId::for_family(family, bold, italic))
}

/// Register every embedded face with egui so the spread preview uses the same
/// outlines as the PDF engine.
pub fn install_egui_fonts(ctx: &egui::Context) {
    let mut definitions = egui::FontDefinitions::default();
    for face in FaceId::ALL {
        let key = face.label().to_string();
        definitions.font_data.insert(
            key.clone(),
            Arc::new(egui::FontData::from_owned(face.bytes().to_vec())),
        );
        definitions.families.insert(
            egui::FontFamily::Name(key.clone().into()),
            vec![key.clone()],
        );
    }

    // The cover rasterizer uses the bundled Ubuntu Light face for spine
    // typography. Register the same face for the blueprint preview so the
    // on-screen spine title and the exported raster agree.
    let spine_key = crate::cover_art::SPINE_FONT_NAME.to_string();
    definitions.font_data.insert(
        spine_key.clone(),
        Arc::new(egui::FontData::from_owned(
            epaint_default_fonts::UBUNTU_LIGHT.to_vec(),
        )),
    );
    definitions.families.insert(
        egui::FontFamily::Name(spine_key.clone().into()),
        vec![spine_key],
    );
    // Make the embedded faces available as fallbacks for ordinary egui text
    // (labels, menus, the Markdown editor) as well as the dedicated page
    // families used by the spread.
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        if let Some(fonts) = definitions.families.get_mut(&family) {
            for face in [FaceId::LiberationRegular, FaceId::EbGaramondRegular] {
                let key = face.label().to_string();
                if !fonts.contains(&key) {
                    fonts.push(key);
                }
            }
        }
    }
    ctx.set_fonts(definitions);
}
