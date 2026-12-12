//! Typesetting models and the debounced pagination controller.

pub mod fonts;
pub mod front_matter;
pub mod import;
pub mod layout;
pub mod pdf;

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum TitlePageStyle {
    #[default]
    ClassicCentered,
    ModernLeft,
    FramedOrnament,
}

impl TitlePageStyle {
    pub const ALL: [Self; 3] = [
        Self::ClassicCentered,
        Self::ModernLeft,
        Self::FramedOrnament,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::ClassicCentered => "Classic Centered",
            Self::ModernLeft => "Modern Left-Aligned",
            Self::FramedOrnament => "Framed Ornament",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum BookFont {
    EBGaramond,
    #[default]
    LiberationSerif,
}

impl BookFont {
    pub const ALL: [Self; 2] = [Self::EBGaramond, Self::LiberationSerif];

    pub const fn label(self) -> &'static str {
        match self {
            Self::EBGaramond => "EB Garamond",
            Self::LiberationSerif => "Liberation Serif",
        }
    }

    pub const fn family(self) -> &'static str {
        self.label()
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TrimPreset {
    Pocket,
    Trade,
    LegalOctavo,
    LargeTrade,
    #[default]
    Custom,
}

impl TrimPreset {
    pub const ALL: [Self; 5] = [
        Self::Pocket,
        Self::Trade,
        Self::LegalOctavo,
        Self::LargeTrade,
        Self::Custom,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Pocket => "Pocket · 133 × 172 mm",
            Self::Trade => "Trade · 5.25 × 8.25 in",
            Self::LegalOctavo => "Legal Octavo · 6.0 × 8.0 in",
            Self::LargeTrade => "Large Trade · 6.25 × 8.25 in",
            Self::Custom => "Custom",
        }
    }

    pub fn size_mm(self) -> Option<(f64, f64)> {
        match self {
            Self::Pocket => Some((133.0, 172.0)),
            Self::Trade => Some((5.25 * 25.4, 8.25 * 25.4)),
            Self::LegalOctavo => Some((6.0 * 25.4, 8.0 * 25.4)),
            Self::LargeTrade => Some((6.25 * 25.4, 8.25 * 25.4)),
            Self::Custom => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum ChapterStart {
    Continuous,
    NewPage,
    #[default]
    Recto,
}

impl ChapterStart {
    pub const ALL: [Self; 3] = [Self::Continuous, Self::NewPage, Self::Recto];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Continuous => "Continuous",
            Self::NewPage => "New page",
            Self::Recto => "Right-hand page",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TypesetSettings {
    pub trim: TrimPreset,
    pub custom_width_mm: f64,
    pub custom_height_mm: f64,
    pub margin_inside_mm: f64,
    pub margin_outside_mm: f64,
    pub margin_top_mm: f64,
    pub margin_bottom_mm: f64,
    pub body_font: BookFont,
    pub font_size_pt: f64,
    pub leading: f64,
    pub justify: bool,
    pub hyphenate: bool,
    pub first_line_indent_em: f64,
    pub drop_cap: bool,
    pub drop_cap_lines: u8,
    pub scene_break: String,
    pub chapter_start: ChapterStart,
    pub header_verso: String,
    pub header_recto: String,
    pub signature_sheets: u32,
    pub signature_padding: bool,
}

impl Default for TypesetSettings {
    fn default() -> Self {
        Self {
            trim: TrimPreset::Trade,
            custom_width_mm: 148.0,
            custom_height_mm: 210.0,
            margin_inside_mm: 18.0,
            margin_outside_mm: 14.0,
            margin_top_mm: 16.0,
            margin_bottom_mm: 18.0,
            body_font: BookFont::LiberationSerif,
            font_size_pt: 11.0,
            leading: 1.38,
            justify: true,
            hyphenate: true,
            first_line_indent_em: 1.2,
            drop_cap: false,
            drop_cap_lines: 2,
            scene_break: "❦".to_string(),
            chapter_start: ChapterStart::Recto,
            header_verso: "{title}".to_string(),
            header_recto: "{chapter}".to_string(),
            signature_sheets: 4,
            signature_padding: true,
        }
    }
}

impl TypesetSettings {
    pub fn trim_size_mm(&self) -> (f64, f64) {
        self.trim.size_mm().unwrap_or((
            self.custom_width_mm.max(10.0),
            self.custom_height_mm.max(10.0),
        ))
    }

    pub fn trim_size_pt(&self) -> (f64, f64) {
        let (width, height) = self.trim_size_mm();
        (
            width * crate::layout::PT_PER_MM,
            height * crate::layout::PT_PER_MM,
        )
    }

    pub fn text_width_pt(&self) -> f64 {
        let (width, _) = self.trim_size_mm();
        (width - self.margin_inside_mm - self.margin_outside_mm).max(10.0)
            * crate::layout::PT_PER_MM
    }

    pub fn text_height_pt(&self) -> f64 {
        let (_, height) = self.trim_size_mm();
        (height - self.margin_top_mm - self.margin_bottom_mm).max(10.0) * crate::layout::PT_PER_MM
    }

    pub fn line_height_pt(&self) -> f64 {
        self.font_size_pt * self.leading
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct InlineRun {
    pub text: String,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub bold: bool,
}

impl InlineRun {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            italic: false,
            bold: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Block {
    Paragraph(Vec<InlineRun>),
    Heading { level: u8, runs: Vec<InlineRun> },
    BlockQuote(Vec<InlineRun>),
    SceneBreak,
    HorizontalRule,
}

impl Block {
    pub fn plain_paragraph(text: impl Into<String>) -> Self {
        Self::Paragraph(vec![InlineRun::plain(text)])
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Chapter {
    pub id: u64,
    pub title: String,
    pub blocks: Vec<Block>,
    #[serde(default)]
    pub markdown: String,
}

impl Chapter {
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        let title = title.into();
        Self {
            id,
            blocks: Vec::new(),
            markdown: format!("# {title}\n\n"),
            title,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FrontMatter {
    pub half_title: bool,
    pub title_page: bool,
    pub title_style: TitlePageStyle,
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub source_credit: String,
    pub ornament: String,
    pub imprint: String,
    pub imprint_year: String,
    pub copyright_page: bool,
    pub source_author: String,
    pub source_url: String,
    pub typeset_by: String,
    pub edition_notice: String,
    pub disclaimer: String,
    pub dedication: String,
    pub colophon: ColophonSpec,
}

impl Default for FrontMatter {
    fn default() -> Self {
        Self {
            half_title: false,
            title_page: true,
            title_style: TitlePageStyle::ClassicCentered,
            title: String::new(),
            subtitle: String::new(),
            author: String::new(),
            source_credit: String::new(),
            ornament: "❦".to_string(),
            imprint: String::new(),
            imprint_year: String::new(),
            copyright_page: true,
            source_author: String::new(),
            source_url: String::new(),
            typeset_by: "Typeset and hand-bound by Prisma Chill".to_string(),
            edition_notice: "First Private Edition — Hand-Bound Copy".to_string(),
            disclaimer: String::new(),
            dedication: String::new(),
            colophon: ColophonSpec::default(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ColophonSpec {
    pub enabled: bool,
    pub recto: bool,
    pub typeface: String,
    pub paper_stock: String,
    pub binding: String,
    pub software_credit: String,
    pub completion_date: String,
    pub location: String,
    pub custom_text: String,
}

impl Default for ColophonSpec {
    fn default() -> Self {
        Self {
            enabled: false,
            recto: true,
            typeface: String::new(),
            paper_stock: "20 lb short-grain bond".to_string(),
            binding: "Hand-sewn 6-hole kettle stitch in Lineco Neutral pH PVA".to_string(),
            software_credit: "Typeset and imposed in FolioFold".to_string(),
            completion_date: String::new(),
            location: String::new(),
            custom_text: String::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct BookManuscript {
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub imprint: String,
    pub chapters: Vec<Chapter>,
    pub front_matter: FrontMatter,
    pub colophon: ColophonSpec,
}

impl BookManuscript {
    pub fn blank() -> Self {
        let front_matter = FrontMatter {
            title: "Untitled Book".to_string(),
            ..FrontMatter::default()
        };
        let mut book = Self {
            title: "Untitled Book".to_string(),
            subtitle: String::new(),
            author: String::new(),
            imprint: String::new(),
            chapters: vec![Chapter::new(1, "Chapter One")],
            front_matter,
            colophon: ColophonSpec::default(),
        };
        book.sync_front_matter_metadata();
        book
    }

    pub fn next_chapter_id(&self) -> u64 {
        self.chapters
            .iter()
            .map(|chapter| chapter.id)
            .max()
            .unwrap_or(0)
            + 1
    }

    pub fn sync_front_matter_metadata(&mut self) {
        if self.front_matter.title.trim().is_empty() {
            self.front_matter.title = self.title.clone();
        }
        if self.front_matter.subtitle.trim().is_empty() {
            self.front_matter.subtitle = self.subtitle.clone();
        }
        if self.front_matter.author.trim().is_empty() {
            self.front_matter.author = self.author.clone();
        }
        if self.front_matter.imprint.trim().is_empty() {
            self.front_matter.imprint = self.imprint.clone();
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum PageKind {
    HalfTitle,
    Title,
    Copyright,
    Dedication,
    ChapterStart,
    Body,
    Colophon,
    Blank,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypesetGlyph {
    pub face: fonts::FaceId,
    pub glyph_id: u16,
    pub x_pt: f64,
    pub y_pt: f64,
    pub size_pt: f64,
    pub width_pt: f64,
    pub color: [u8; 3],
    pub text: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypesetRun {
    pub text: String,
    pub font: BookFont,
    pub face: fonts::FaceId,
    pub size_pt: f64,
    pub italic: bool,
    pub bold: bool,
    pub x_pt: f64,
    pub width_pt: f64,
    pub color: [u8; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypesetLine {
    pub baseline_pt: f64,
    pub x_pt: f64,
    pub width_pt: f64,
    pub height_pt: f64,
    pub runs: Vec<TypesetRun>,
    pub glyphs: Vec<TypesetGlyph>,
    pub paragraph_id: u64,
    pub last_in_paragraph: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypesetRule {
    pub x1_pt: f64,
    pub y1_pt: f64,
    pub x2_pt: f64,
    pub y2_pt: f64,
    pub width_pt: f64,
    pub color: [u8; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypesetPage {
    pub physical_index: u32,
    pub folio: Option<u32>,
    pub recto: bool,
    pub kind: PageKind,
    pub chapter_index: Option<usize>,
    pub chapter_title: String,
    pub header: String,
    pub signature: u32,
    pub width_pt: f64,
    pub height_pt: f64,
    pub lines: Vec<TypesetLine>,
    pub ornaments: Vec<TypesetLine>,
    pub rules: Vec<TypesetRule>,
    pub drop_cap: Option<DropCap>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DropCap {
    pub text: String,
    pub face: fonts::FaceId,
    pub x_pt: f64,
    pub top_pt: f64,
    pub size_pt: f64,
    pub lines: u8,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct TypesetDocument {
    pub pages: Vec<TypesetPage>,
    pub total_pages: u32,
    pub trim_width_mm: f64,
    pub trim_height_mm: f64,
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub signature_pages: u32,
    pub warnings: Vec<String>,
}

impl TypesetDocument {
    pub fn signature_count(&self) -> u32 {
        if self.signature_pages == 0 {
            0
        } else {
            self.total_pages.div_ceil(self.signature_pages)
        }
    }

    pub fn signature_pages(&self) -> u32 {
        self.signature_pages
    }

    pub fn signature_boundary_label(&self, index: u32) -> String {
        let pages = self.signature_pages.max(1);
        let start = index.saturating_sub(1) * pages + 1;
        let end = (start + pages - 1).min(self.total_pages);
        format!("Sig {}: pp. {start}–{end}", index)
    }
}

#[derive(Debug, Default)]
pub struct TypesetController {
    dirty: bool,
    last_edit: Option<Instant>,
    generation: u64,
    last_error: Option<String>,
}

impl TypesetController {
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.last_edit = Some(Instant::now());
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn due(&self) -> bool {
        self.dirty
            && self
                .last_edit
                .is_some_and(|time| time.elapsed() >= Duration::from_millis(250))
    }

    pub fn take_due(&mut self) -> Option<u64> {
        if self.due() {
            self.dirty = false;
            Some(self.generation)
        } else {
            None
        }
    }

    pub fn mark_clean(&mut self) {
        self.dirty = false;
        self.last_edit = None;
    }

    pub fn set_error(&mut self, error: Option<String>) {
        self.last_error = error;
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }
}
