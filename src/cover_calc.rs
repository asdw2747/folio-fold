//! Cover and case geometry for the Cover & Case Studio.
//!
//! All dimensions are millimetres in a top-left-origin design space. The PDF
//! writer converts the final rectangles to PDF points and a bottom-left origin.
//!
//! The hardcover formulas keep the spine strip centred over the text-block
//! spine while preserving the configured hinge gap:
//!
//! ```text
//! board_width = trim_width + squares - hinge_gap - board_thickness
//! spine_strip_width = spine_width + 2 * board_thickness
//! case_width = 2 * board_width + 2 * hinge_gap + spine_strip_width
//! cloth_width = case_width + 2 * turn_in
//! ```

use serde::{Deserialize, Serialize};

use crate::layout::PT_PER_MM;

/// Pixels per metre for a 300 DPI raster (300 / 0.0254 = 11811.02...).
pub const PX_PER_METER_300_DPI: u32 = 11_811;
pub const DPI_300: f64 = 300.0;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum CoverStyle {
    #[default]
    Softcover,
    Hardcover,
}

impl CoverStyle {
    pub const ALL: [Self; 2] = [Self::Softcover, Self::Hardcover];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Softcover => "Cardstock Drawn-On Softcover",
            Self::Hardcover => "Hardcover Case (Chipboard + Bookcloth)",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Softcover => "Softcover",
            Self::Hardcover => "Hardcover",
        }
    }

    pub const fn detail(self) -> &'static str {
        match self {
            Self::Softcover => "One flat cardstock wrap with two spine creases.",
            Self::Hardcover => "Separate boards, spine strip, and a full cloth wrap.",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum TextPaper {
    #[default]
    Bond20ShortGrain,
    Bond24,
    Bond28,
    Custom,
}

impl TextPaper {
    pub const ALL: [Self; 4] = [
        Self::Bond20ShortGrain,
        Self::Bond24,
        Self::Bond28,
        Self::Custom,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Bond20ShortGrain => "20 lb short-grain",
            Self::Bond24 => "24 lb",
            Self::Bond28 => "28 lb",
            Self::Custom => "Custom caliper",
        }
    }

    pub const fn detail(self) -> &'static str {
        match self {
            Self::Bond20ShortGrain => "0.10 mm / sheet",
            Self::Bond24 => "0.12 mm / sheet",
            Self::Bond28 => "0.14 mm / sheet",
            Self::Custom => "Enter measured caliper",
        }
    }

    pub fn caliper_mm(self, custom_mm: f64) -> f64 {
        match self {
            Self::Bond20ShortGrain => 0.10,
            Self::Bond24 => 0.12,
            Self::Bond28 => 0.14,
            Self::Custom => custom_mm,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum BoardPreset {
    #[default]
    Pt60,
    Pt80,
    Custom,
}

impl BoardPreset {
    pub const ALL: [Self; 3] = [Self::Pt60, Self::Pt80, Self::Custom];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Pt60 => "60 pt / 1.5 mm",
            Self::Pt80 => "80 pt / 2.0 mm",
            Self::Custom => "Custom",
        }
    }

    pub fn thickness_mm(self, custom_mm: f64) -> f64 {
        match self {
            Self::Pt60 => 1.5,
            Self::Pt80 => 2.0,
            Self::Custom => custom_mm,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum TemplateSheet {
    #[default]
    TabloidLandscape,
    TabloidPortrait,
    LetterLandscape,
    LetterPortrait,
    LegalLandscape,
    LegalPortrait,
}

impl TemplateSheet {
    pub const ALL: [Self; 6] = [
        Self::TabloidLandscape,
        Self::TabloidPortrait,
        Self::LetterLandscape,
        Self::LetterPortrait,
        Self::LegalLandscape,
        Self::LegalPortrait,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::TabloidLandscape => "US Tabloid · landscape",
            Self::TabloidPortrait => "US Tabloid · portrait",
            Self::LetterLandscape => "US Letter · landscape",
            Self::LetterPortrait => "US Letter · portrait",
            Self::LegalLandscape => "US Legal · landscape",
            Self::LegalPortrait => "US Legal · portrait",
        }
    }

    /// Width and height in millimetres.
    pub const fn size_mm(self) -> (f64, f64) {
        match self {
            Self::TabloidLandscape => (431.8, 279.4),
            Self::TabloidPortrait => (279.4, 431.8),
            Self::LetterLandscape => (279.4, 215.9),
            Self::LetterPortrait => (215.9, 279.4),
            Self::LegalLandscape => (355.6, 215.9),
            Self::LegalPortrait => (215.9, 355.6),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum PrintSheet {
    /// Exact cover size plus the white mark margin when marks are enabled.
    #[default]
    CoverSize,
    LetterPortrait,
    LetterLandscape,
    LegalPortrait,
    LegalLandscape,
}

impl PrintSheet {
    pub const ALL: [Self; 5] = [
        Self::CoverSize,
        Self::LetterPortrait,
        Self::LetterLandscape,
        Self::LegalPortrait,
        Self::LegalLandscape,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::CoverSize => "Cover size",
            Self::LetterPortrait => "US Letter · portrait",
            Self::LetterLandscape => "US Letter · landscape",
            Self::LegalPortrait => "US Legal · portrait",
            Self::LegalLandscape => "US Legal · landscape",
        }
    }

    /// Sheet width and height in millimetres. `None` uses the cover size plus
    /// the white mark margin.
    pub const fn size_mm(self) -> Option<(f64, f64)> {
        match self {
            Self::CoverSize => None,
            Self::LetterPortrait => Some((215.9, 279.4)),
            Self::LetterLandscape => Some((279.4, 215.9)),
            Self::LegalPortrait => Some((215.9, 355.6)),
            Self::LegalLandscape => Some((355.6, 215.9)),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum TextBlockMode {
    #[default]
    Calculated,
    Measured,
}

impl TextBlockMode {
    pub const ALL: [Self; 2] = [Self::Calculated, Self::Measured];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Calculated => "Calculated / Preset",
            Self::Measured => "Measured Text Block",
        }
    }
}

fn default_measured_width() -> f64 {
    148.0
}

fn default_measured_height() -> f64 {
    210.0
}

fn default_measured_spine() -> f64 {
    13.8
}

fn default_fore_edge_allowance() -> f64 {
    1.5
}

fn default_spine_wrap_allowance() -> f64 {
    0.4
}

pub fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum SpineFormula {
    /// Existing standalone formula: leaves × caliper × (1 + swell%).
    #[default]
    PercentSwell,
    /// Typeset Studio sync formula: (pages / 2) × caliper + swell (mm).
    MillimeterSwell,
}

impl SpineFormula {
    pub const fn label(self) -> &'static str {
        match self {
            Self::PercentSwell => "Percentage swell",
            Self::MillimeterSwell => "Millimetre swell (Typeset sync)",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CoverSettings {
    pub style: CoverStyle,
    pub sync_from_pdf: bool,
    pub trim_width_mm: f64,
    pub trim_height_mm: f64,
    pub sheet_count: u32,
    pub signature_count: u32,
    #[serde(default)]
    pub text_block_mode: TextBlockMode,
    #[serde(default = "default_measured_width")]
    pub measured_width_mm: f64,
    #[serde(default = "default_measured_height")]
    pub measured_height_mm: f64,
    #[serde(default = "default_measured_spine")]
    pub measured_spine_mm: f64,
    #[serde(default = "default_fore_edge_allowance")]
    pub fore_edge_allowance_mm: f64,
    #[serde(default = "default_spine_wrap_allowance")]
    pub spine_wrap_allowance_mm: f64,
    pub paper: TextPaper,
    pub custom_caliper_mm: f64,
    pub swell_percent: f64,
    pub spine_formula: SpineFormula,
    pub swell_mm: f64,
    pub softcover_bleed: bool,
    pub softcover_bleed_mm: f64,
    pub board: BoardPreset,
    pub custom_board_mm: f64,
    pub squares_mm: f64,
    pub hinge_gap_mm: f64,
    pub turn_in_mm: f64,
    pub gesso_panel: bool,
    pub gesso_margin_mm: f64,
    pub template_sheet: TemplateSheet,
    pub template_margin_mm: f64,
    pub template_overlap_mm: f64,
    #[serde(default)]
    pub print_sheet: PrintSheet,
    #[serde(default = "default_true")]
    pub include_trim_marks: bool,
}

impl Default for CoverSettings {
    fn default() -> Self {
        Self {
            style: CoverStyle::Softcover,
            sync_from_pdf: true,
            trim_width_mm: 148.0,
            trim_height_mm: 210.0,
            sheet_count: 128,
            signature_count: 8,
            text_block_mode: TextBlockMode::Calculated,
            measured_width_mm: default_measured_width(),
            measured_height_mm: default_measured_height(),
            measured_spine_mm: default_measured_spine(),
            fore_edge_allowance_mm: default_fore_edge_allowance(),
            spine_wrap_allowance_mm: default_spine_wrap_allowance(),
            paper: TextPaper::Bond20ShortGrain,
            custom_caliper_mm: 0.10,
            swell_percent: 8.0,
            spine_formula: SpineFormula::PercentSwell,
            swell_mm: 0.0,
            softcover_bleed: true,
            softcover_bleed_mm: 3.0,
            board: BoardPreset::Pt60,
            custom_board_mm: 1.5,
            squares_mm: 3.5,
            hinge_gap_mm: 7.0,
            turn_in_mm: 18.0,
            gesso_panel: false,
            gesso_margin_mm: 20.0,
            template_sheet: TemplateSheet::TabloidLandscape,
            template_margin_mm: 10.0,
            template_overlap_mm: 10.0,
            print_sheet: PrintSheet::CoverSize,
            include_trim_marks: true,
        }
    }
}

impl CoverSettings {
    pub fn caliper_mm(&self) -> f64 {
        self.paper.caliper_mm(self.custom_caliper_mm)
    }

    pub fn board_thickness_mm(&self) -> f64 {
        self.board.thickness_mm(self.custom_board_mm)
    }

    pub fn is_measured_block(&self) -> bool {
        self.text_block_mode == TextBlockMode::Measured
    }

    /// Physical ruler measurements when Measured Text Block mode is active.
    pub fn measured_block_mm(&self) -> Option<(f64, f64, f64)> {
        self.is_measured_block().then_some((
            self.measured_width_mm,
            self.measured_height_mm,
            self.measured_spine_mm,
        ))
    }

    /// Cover-panel width used for the wrap layout.
    pub fn effective_trim_width_mm(&self) -> f64 {
        if !self.is_measured_block() {
            self.trim_width_mm
        } else if self.style == CoverStyle::Softcover {
            self.measured_width_mm + self.fore_edge_allowance_mm
        } else {
            self.measured_width_mm
        }
    }

    pub fn effective_trim_height_mm(&self) -> f64 {
        if self.is_measured_block() {
            self.measured_height_mm
        } else {
            self.trim_height_mm
        }
    }

    /// Spine width used for geometry. In measured softcover mode this includes
    /// the spine-fold wrap allowance; measured hardcover uses the physical
    /// spine directly.
    pub fn effective_spine_width_mm(&self) -> f64 {
        if !self.is_measured_block() {
            self.spine_width_mm()
        } else if self.style == CoverStyle::Softcover {
            self.measured_spine_mm + self.spine_wrap_allowance_mm
        } else {
            self.measured_spine_mm
        }
    }

    /// Exact text-block spine width after sewing swell.
    pub fn spine_width_mm(&self) -> f64 {
        match self.spine_formula {
            SpineFormula::PercentSwell => {
                f64::from(self.sheet_count) * self.caliper_mm() * (1.0 + self.swell_percent / 100.0)
            }
            SpineFormula::MillimeterSwell => {
                f64::from(self.sheet_count) * self.caliper_mm() + self.swell_mm.max(0.0)
            }
        }
    }

    pub fn build_geometry(&self) -> Result<CoverGeometry, String> {
        build_geometry(self)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointMm {
    pub x: f64,
    pub y: f64,
}

impl PointMm {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Rectangle in top-left-origin millimetre space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RectMm {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectMm {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    pub fn center(self) -> PointMm {
        PointMm::new(self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    pub fn inset(self, margin: f64) -> Self {
        Self::new(
            self.x + margin,
            self.y + margin,
            (self.width - margin * 2.0).max(0.0),
            (self.height - margin * 2.0).max(0.0),
        )
    }

    pub fn contains(self, point: PointMm) -> bool {
        point.x >= self.x
            && point.x <= self.right()
            && point.y >= self.y
            && point.y <= self.bottom()
    }

    pub fn lines(self) -> [LineMm; 4] {
        [
            LineMm::new(
                PointMm::new(self.x, self.y),
                PointMm::new(self.right(), self.y),
                LineKind::Cut,
            ),
            LineMm::new(
                PointMm::new(self.right(), self.y),
                PointMm::new(self.right(), self.bottom()),
                LineKind::Cut,
            ),
            LineMm::new(
                PointMm::new(self.right(), self.bottom()),
                PointMm::new(self.x, self.bottom()),
                LineKind::Cut,
            ),
            LineMm::new(
                PointMm::new(self.x, self.bottom()),
                PointMm::new(self.x, self.y),
                LineKind::Cut,
            ),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Cut,
    Score,
    Guide,
    Gesso,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineMm {
    pub a: PointMm,
    pub b: PointMm,
    pub kind: LineKind,
}

impl LineMm {
    pub const fn new(a: PointMm, b: PointMm, kind: LineKind) -> Self {
        Self { a, b, kind }
    }

    pub const fn vertical(x: f64, y0: f64, y1: f64, kind: LineKind) -> Self {
        Self::new(PointMm::new(x, y0), PointMm::new(x, y1), kind)
    }

    pub const fn horizontal(y: f64, x0: f64, x1: f64, kind: LineKind) -> Self {
        Self::new(PointMm::new(x0, y), PointMm::new(x1, y), kind)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoverPiece {
    pub name: &'static str,
    pub width_mm: f64,
    pub height_mm: f64,
    pub count: u32,
    pub note: &'static str,
}

impl CoverPiece {
    fn new(
        name: &'static str,
        width_mm: f64,
        height_mm: f64,
        count: u32,
        note: &'static str,
    ) -> Self {
        Self {
            name,
            width_mm,
            height_mm,
            count,
            note,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoverGeometry {
    pub style: CoverStyle,
    pub trim_width_mm: f64,
    pub trim_height_mm: f64,
    pub spine_width_mm: f64,
    pub full_width_mm: f64,
    pub full_height_mm: f64,
    pub bleed_mm: f64,
    pub board_thickness_mm: f64,
    pub squares_mm: f64,
    pub hinge_gap_mm: f64,
    pub turn_in_mm: f64,
    pub back_panel: RectMm,
    pub spine_panel: RectMm,
    pub front_panel: RectMm,
    pub case_rect: RectMm,
    pub turn_in_rect: Option<RectMm>,
    pub boards: Vec<RectMm>,
    pub spine_strip: Option<RectMm>,
    pub hinge_lines: Vec<LineMm>,
    pub score_lines: Vec<LineMm>,
    pub guide_lines: Vec<LineMm>,
    pub gesso_panel: Option<RectMm>,
    pub pieces: Vec<CoverPiece>,
    pub warnings: Vec<String>,
}

impl CoverGeometry {
    pub fn full_rect(&self) -> RectMm {
        RectMm::new(0.0, 0.0, self.full_width_mm, self.full_height_mm)
    }

    pub fn pixel_size(&self, dpi: f64) -> (u32, u32) {
        (
            mm_to_px(self.full_width_mm, dpi),
            mm_to_px(self.full_height_mm, dpi),
        )
    }

    pub fn pixel_size_300(&self) -> (u32, u32) {
        self.pixel_size(DPI_300)
    }
}

pub fn mm_to_pt(mm: f64) -> f64 {
    mm * PT_PER_MM
}

pub fn mm_to_px(mm: f64, dpi: f64) -> u32 {
    ((mm / 25.4 * dpi).round().max(0.0) as u32).max(1)
}

fn check_range(name: &str, value: f64, min: f64, max: f64) -> Result<(), String> {
    if !value.is_finite() {
        return Err(format!("{name} must be a finite number."));
    }
    if value < min || value > max {
        let unit = if name.contains("swell") { "%" } else { "mm" };
        return Err(format!(
            "{name} must be between {min:.1} and {max:.1} {unit}."
        ));
    }
    Ok(())
}

fn check_count(name: &str, value: u32, min: u32, max: u32) -> Result<(), String> {
    if value < min || value > max {
        return Err(format!("{name} must be between {min} and {max}."));
    }
    Ok(())
}

pub fn build_geometry(settings: &CoverSettings) -> Result<CoverGeometry, String> {
    check_range("Template margin", settings.template_margin_mm, 3.0, 40.0)?;
    check_range("Template overlap", settings.template_overlap_mm, 0.0, 80.0)?;

    if settings.is_measured_block() {
        check_range("Measured width", settings.measured_width_mm, 10.0, 1000.0)?;
        check_range("Measured height", settings.measured_height_mm, 10.0, 1000.0)?;
        check_range("Measured spine", settings.measured_spine_mm, 0.1, 200.0)?;
        check_range(
            "Fore-edge allowance",
            settings.fore_edge_allowance_mm,
            0.0,
            3.0,
        )?;
        check_range(
            "Spine wrap allowance",
            settings.spine_wrap_allowance_mm,
            0.0,
            1.5,
        )?;
    } else {
        check_range("Trim width", settings.trim_width_mm, 20.0, 1000.0)?;
        check_range("Trim height", settings.trim_height_mm, 20.0, 1000.0)?;
        check_range("Caliper", settings.caliper_mm(), 0.02, 2.0)?;
        check_range("Sewing swell", settings.swell_percent, 0.0, 100.0)?;
        check_count("Sheet count", settings.sheet_count, 1, 10_000)?;
        check_count("Signature count", settings.signature_count, 1, 1_000)?;
    }

    let spine = settings.effective_spine_width_mm();
    if spine <= 0.0 || !spine.is_finite() {
        return Err("The spine width must be greater than zero.".to_string());
    }

    match settings.style {
        CoverStyle::Softcover => build_softcover(settings, spine),
        CoverStyle::Hardcover => build_hardcover(settings, spine),
    }
}

fn build_softcover(settings: &CoverSettings, spine: f64) -> Result<CoverGeometry, String> {
    check_range("Trim bleed", settings.softcover_bleed_mm, 0.0, 30.0)?;
    let bleed = if settings.softcover_bleed {
        settings.softcover_bleed_mm
    } else {
        0.0
    };
    let trim_width = settings.effective_trim_width_mm();
    let trim_height = settings.effective_trim_height_mm();
    let full_width = trim_width * 2.0 + spine + bleed * 2.0;
    let full_height = trim_height + bleed * 2.0;
    let back_panel = RectMm::new(bleed, bleed, trim_width, trim_height);
    let spine_panel = RectMm::new(bleed + trim_width, bleed, spine, trim_height);
    let front_panel = RectMm::new(bleed + trim_width + spine, bleed, trim_width, trim_height);
    let trim_rect = RectMm::new(bleed, bleed, trim_width * 2.0 + spine, trim_height);
    let score_lines = vec![
        LineMm::vertical(
            bleed + trim_width,
            bleed,
            bleed + trim_height,
            LineKind::Score,
        ),
        LineMm::vertical(
            bleed + trim_width + spine,
            bleed,
            bleed + trim_height,
            LineKind::Score,
        ),
    ];
    let mut guide_lines = Vec::new();
    if bleed > 0.0 {
        guide_lines.extend(trim_rect.lines().map(|line| LineMm {
            kind: LineKind::Guide,
            ..line
        }));
    }
    let pieces = vec![
        CoverPiece::new(
            "Full Wrap",
            full_width,
            full_height,
            1,
            "Cardstock cover with spine creases",
        ),
        CoverPiece::new(
            "Back Panel",
            trim_width,
            trim_height,
            1,
            "Trim area, left of spine",
        ),
        CoverPiece::new(
            "Spine Panel",
            spine,
            trim_height,
            1,
            "Between the two crease lines",
        ),
        CoverPiece::new(
            "Front Panel",
            trim_width,
            trim_height,
            1,
            "Trim area, right of spine",
        ),
    ];
    let mut warnings = Vec::new();
    if settings.softcover_bleed && bleed > 0.0 {
        warnings.push(format!(
            "Trim bleed is enabled: the wrap includes {bleed:.1} mm on every outside edge."
        ));
    }
    if spine > 30.0 {
        warnings.push(
            "This is a thick spine for a drawn-on softcover; verify the crease and glue allowance."
                .to_string(),
        );
    }

    Ok(CoverGeometry {
        style: CoverStyle::Softcover,
        trim_width_mm: trim_width,
        trim_height_mm: trim_height,
        spine_width_mm: spine,
        full_width_mm: full_width,
        full_height_mm: full_height,
        bleed_mm: bleed,
        board_thickness_mm: 0.0,
        squares_mm: 0.0,
        hinge_gap_mm: 0.0,
        turn_in_mm: 0.0,
        back_panel,
        spine_panel,
        front_panel,
        case_rect: RectMm::new(0.0, 0.0, full_width, full_height),
        turn_in_rect: None,
        boards: Vec::new(),
        spine_strip: None,
        hinge_lines: Vec::new(),
        score_lines,
        guide_lines,
        gesso_panel: None,
        pieces,
        warnings,
    })
}

fn build_hardcover(settings: &CoverSettings, spine: f64) -> Result<CoverGeometry, String> {
    let board_thickness = settings.board_thickness_mm();
    check_range("Board thickness", board_thickness, 0.2, 5.0)?;
    check_range("Cover squares", settings.squares_mm, 0.0, 30.0)?;
    check_range("Hinge gap", settings.hinge_gap_mm, 0.0, 30.0)?;
    check_range("Bookcloth turn-in", settings.turn_in_mm, 0.0, 50.0)?;
    check_range("Gesso panel margin", settings.gesso_margin_mm, 0.0, 500.0)?;

    let trim_width = settings.effective_trim_width_mm();
    let trim_height = settings.effective_trim_height_mm();
    let squares = settings.squares_mm;
    let hinge = settings.hinge_gap_mm;
    let turn_in = settings.turn_in_mm;
    let board_width = trim_width + squares - hinge - board_thickness;
    let board_height = trim_height + squares * 2.0;
    if board_width <= 5.0 {
        return Err(format!(
            "Board width would be {board_width:.1} mm. Reduce the hinge gap or board thickness, \
             or increase the trim width."
        ));
    }
    if board_height <= 5.0 {
        return Err("Board height must be greater than 5 mm.".to_string());
    }
    let spine_strip_width = spine + board_thickness * 2.0;
    let case_width = board_width * 2.0 + hinge * 2.0 + spine_strip_width;
    let case_height = board_height;
    let full_width = case_width + turn_in * 2.0;
    let full_height = case_height + turn_in * 2.0;

    let case_rect = RectMm::new(turn_in, turn_in, case_width, case_height);
    let back_board = RectMm::new(turn_in, turn_in, board_width, board_height);
    let spine_strip = RectMm::new(
        turn_in + board_width + hinge,
        turn_in,
        spine_strip_width,
        board_height,
    );
    let front_board = RectMm::new(
        turn_in + board_width + hinge + spine_strip_width + hinge,
        turn_in,
        board_width,
        board_height,
    );
    let boards = vec![back_board, front_board];
    let hinge_lines = vec![
        LineMm::vertical(
            turn_in + board_width,
            turn_in,
            turn_in + board_height,
            LineKind::Score,
        ),
        LineMm::vertical(
            turn_in + board_width + hinge,
            turn_in,
            turn_in + board_height,
            LineKind::Score,
        ),
        LineMm::vertical(
            turn_in + board_width + hinge + spine_strip_width,
            turn_in,
            turn_in + board_height,
            LineKind::Score,
        ),
        LineMm::vertical(
            turn_in + board_width + hinge + spine_strip_width + hinge,
            turn_in,
            turn_in + board_height,
            LineKind::Score,
        ),
    ];
    let guide_lines = case_rect
        .lines()
        .into_iter()
        .map(|line| LineMm {
            kind: LineKind::Guide,
            ..line
        })
        .collect::<Vec<_>>();
    let gesso_panel = if settings.gesso_panel {
        let panel = front_board.inset(settings.gesso_margin_mm);
        if panel.width <= 1.0 || panel.height <= 1.0 {
            return Err(
                "The Gesso Paint Panel margin leaves no usable area on the front board."
                    .to_string(),
            );
        }
        Some(panel)
    } else {
        None
    };
    let pieces = vec![
        CoverPiece::new(
            "Front Board",
            board_width,
            board_height,
            1,
            "Chipboard; fore-edge overhang included",
        ),
        CoverPiece::new(
            "Back Board",
            board_width,
            board_height,
            1,
            "Chipboard; fore-edge overhang included",
        ),
        CoverPiece::new(
            "Spine Strip",
            spine_strip_width,
            board_height,
            1,
            "Chipboard; centred over the text-block spine",
        ),
        CoverPiece::new(
            "Full Cloth Wrap",
            full_width,
            full_height,
            1,
            "Bookcloth with turn-in allowance on all sides",
        ),
    ];
    let mut warnings = Vec::new();
    if turn_in < board_thickness * 2.0 {
        warnings.push(
            "Turn-in is less than twice the board thickness; the cloth may be difficult to wrap."
                .to_string(),
        );
    }
    if hinge < board_thickness {
        warnings.push("Hinge gap is narrower than the board thickness.".to_string());
    }
    if settings.gesso_panel {
        warnings.push(
            "The Gesso Paint Panel is a guide overlay only; it is omitted from the print artwork."
                .to_string(),
        );
    }

    Ok(CoverGeometry {
        style: CoverStyle::Hardcover,
        trim_width_mm: trim_width,
        trim_height_mm: trim_height,
        spine_width_mm: spine,
        full_width_mm: full_width,
        full_height_mm: full_height,
        bleed_mm: 0.0,
        board_thickness_mm: board_thickness,
        squares_mm: squares,
        hinge_gap_mm: hinge,
        turn_in_mm: turn_in,
        back_panel: back_board,
        spine_panel: spine_strip,
        front_panel: front_board,
        case_rect,
        turn_in_rect: Some(RectMm::new(0.0, 0.0, full_width, full_height)),
        boards,
        spine_strip: Some(spine_strip),
        hinge_lines,
        score_lines: Vec::new(),
        guide_lines,
        gesso_panel,
        pieces,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    fn softcover_settings() -> CoverSettings {
        CoverSettings {
            style: CoverStyle::Softcover,
            trim_width_mm: 148.0,
            trim_height_mm: 210.0,
            sheet_count: 100,
            swell_percent: 0.0,
            softcover_bleed: true,
            softcover_bleed_mm: 3.0,
            paper: TextPaper::Bond20ShortGrain,
            ..CoverSettings::default()
        }
    }

    fn hardcover_settings() -> CoverSettings {
        CoverSettings {
            style: CoverStyle::Hardcover,
            trim_width_mm: 148.0,
            trim_height_mm: 210.0,
            sheet_count: 120,
            swell_percent: 0.0,
            paper: TextPaper::Bond20ShortGrain,
            board: BoardPreset::Pt60,
            squares_mm: 3.5,
            hinge_gap_mm: 7.0,
            turn_in_mm: 18.0,
            gesso_panel: true,
            gesso_margin_mm: 20.0,
            ..CoverSettings::default()
        }
    }

    #[test]
    fn twenty_pound_short_grain_and_swell_math() {
        assert_eq!(TextPaper::Bond20ShortGrain.caliper_mm(0.5), 0.10);
        assert_eq!(TextPaper::Bond24.caliper_mm(0.5), 0.12);
        assert_eq!(TextPaper::Bond28.caliper_mm(0.5), 0.14);
        assert_eq!(TextPaper::Custom.caliper_mm(0.18), 0.18);

        let mut settings = softcover_settings();
        settings.sheet_count = 100;
        close(settings.spine_width_mm(), 10.0);
        settings.swell_percent = 8.0;
        close(settings.spine_width_mm(), 10.8);
        settings.swell_percent = 0.0;
        settings.paper = TextPaper::Bond24;
        close(settings.spine_width_mm(), 12.0);
        settings.paper = TextPaper::Bond28;
        close(settings.spine_width_mm(), 14.0);
        settings.paper = TextPaper::Custom;
        settings.custom_caliper_mm = 0.18;
        settings.sheet_count = 50;
        settings.swell_percent = 10.0;
        close(settings.spine_width_mm(), 9.9);
    }

    #[test]
    fn softcover_wrap_has_two_creases_one_spine_apart() {
        let settings = softcover_settings();
        let geometry = settings.build_geometry().expect("softcover geometry");
        close(geometry.spine_width_mm, 10.0);
        close(geometry.full_width_mm, 312.0);
        close(geometry.full_height_mm, 216.0);
        close(geometry.back_panel.x, 3.0);
        close(geometry.back_panel.width, 148.0);
        close(geometry.spine_panel.x, 151.0);
        close(geometry.spine_panel.width, 10.0);
        close(geometry.front_panel.x, 161.0);
        close(geometry.front_panel.width, 148.0);
        assert_eq!(geometry.score_lines.len(), 2);
        close(geometry.score_lines[0].a.x, 151.0);
        close(geometry.score_lines[1].a.x, 161.0);
        close(
            (geometry.score_lines[1].a.x - geometry.score_lines[0].a.x).abs(),
            geometry.spine_width_mm,
        );
        assert_eq!(geometry.pieces[0].name, "Full Wrap");
        close(geometry.pieces[0].width_mm, 312.0);
    }

    #[test]
    fn softcover_without_bleed_uses_trim_edges() {
        let mut settings = softcover_settings();
        settings.softcover_bleed = false;
        let geometry = settings.build_geometry().expect("softcover geometry");
        close(geometry.bleed_mm, 0.0);
        close(geometry.full_width_mm, 306.0);
        close(geometry.full_height_mm, 210.0);
        close(geometry.back_panel.x, 0.0);
        close(geometry.spine_panel.x, 148.0);
        close(geometry.front_panel.x, 158.0);
        assert!(geometry.guide_lines.is_empty());
    }

    #[test]
    fn hardcover_boards_spine_and_cloth_are_exact() {
        let settings = hardcover_settings();
        let geometry = settings.build_geometry().expect("hardcover geometry");
        close(geometry.spine_width_mm, 12.0);
        close(geometry.board_thickness_mm, 1.5);
        close(geometry.back_panel.width, 143.0);
        close(geometry.back_panel.height, 217.0);
        close(geometry.spine_panel.width, 15.0);
        close(geometry.spine_panel.height, 217.0);
        close(geometry.front_panel.x, 190.0);
        close(geometry.case_rect.width, 315.0);
        close(geometry.full_width_mm, 351.0);
        close(geometry.full_height_mm, 253.0);
        assert_eq!(geometry.boards.len(), 2);
        assert_eq!(geometry.pieces.len(), 4);
        let piece = |name: &str| {
            geometry
                .pieces
                .iter()
                .find(|piece| piece.name == name)
                .expect("piece")
        };
        close(piece("Front Board").width_mm, 143.0);
        close(piece("Back Board").height_mm, 217.0);
        close(piece("Spine Strip").width_mm, 15.0);
        close(piece("Full Cloth Wrap").width_mm, 351.0);
        close(piece("Full Cloth Wrap").height_mm, 253.0);
        assert_eq!(geometry.hinge_lines.len(), 4);
        close(geometry.hinge_lines[0].a.x, 161.0);
        close(geometry.hinge_lines[1].a.x, 168.0);
        close(geometry.hinge_lines[2].a.x, 183.0);
        close(geometry.hinge_lines[3].a.x, 190.0);
        close(geometry.turn_in_rect.expect("turn-in").width, 351.0);
    }

    #[test]
    fn gesso_panel_is_centered_on_the_front_board() {
        let settings = hardcover_settings();
        let geometry = settings.build_geometry().expect("hardcover geometry");
        let panel = geometry.gesso_panel.expect("gesso panel");
        close(panel.x, 210.0);
        close(panel.y, 38.0);
        close(panel.width, 103.0);
        close(panel.height, 177.0);
        close(panel.center().x, geometry.front_panel.center().x);
        close(panel.center().y, geometry.front_panel.center().y);
    }

    #[test]
    fn gesso_can_be_disabled() {
        let mut settings = hardcover_settings();
        settings.gesso_panel = false;
        let geometry = settings.build_geometry().expect("hardcover geometry");
        assert!(geometry.gesso_panel.is_none());
    }

    #[test]
    fn invalid_dimensions_are_rejected() {
        let mut settings = hardcover_settings();
        settings.trim_width_mm = 20.0;
        settings.hinge_gap_mm = 30.0;
        assert!(settings.build_geometry().is_err());
        settings = softcover_settings();
        settings.sheet_count = 0;
        assert!(settings.build_geometry().is_err());
        settings = softcover_settings();
        settings.swell_percent = f64::NAN;
        assert!(settings.build_geometry().is_err());
        settings = hardcover_settings();
        settings.gesso_margin_mm = 200.0;
        assert!(settings.build_geometry().is_err());
    }

    #[test]
    fn pixel_and_point_conversions_are_print_exact() {
        close(mm_to_pt(25.4), 72.0);
        assert_eq!(mm_to_px(25.4, DPI_300), 300);
        assert_eq!(mm_to_px(100.0, DPI_300), 1181);
        assert_eq!(mm_to_px(0.0, DPI_300), 1);
        assert_eq!(PX_PER_METER_300_DPI, 11_811);
    }

    #[test]
    fn older_cover_settings_default_to_marks_enabled_and_cover_size() {
        let settings = CoverSettings::default();
        let mut value = serde_json::to_value(&settings).expect("serialize");
        let object = value.as_object_mut().expect("cover settings object");
        object.remove("include_trim_marks");
        object.remove("print_sheet");
        let loaded: CoverSettings = serde_json::from_value(value).expect("deserialize");
        assert!(loaded.include_trim_marks);
        assert_eq!(loaded.print_sheet, PrintSheet::CoverSize);
    }

    #[test]
    fn template_sheet_sizes_are_letter_and_tabloid() {
        close(TemplateSheet::LetterLandscape.size_mm().0, 279.4);
        close(TemplateSheet::LetterLandscape.size_mm().1, 215.9);
        close(TemplateSheet::TabloidLandscape.size_mm().0, 431.8);
        close(TemplateSheet::TabloidLandscape.size_mm().1, 279.4);
    }

    #[test]
    fn measured_softcover_applies_wrap_allowances_and_bypasses_spine_formula() {
        let settings = CoverSettings {
            style: CoverStyle::Softcover,
            text_block_mode: TextBlockMode::Measured,
            measured_width_mm: 150.0,
            measured_height_mm: 230.0,
            measured_spine_mm: 20.0,
            fore_edge_allowance_mm: 1.5,
            spine_wrap_allowance_mm: 0.4,
            sheet_count: 0,
            swell_percent: 500.0,
            softcover_bleed: true,
            softcover_bleed_mm: 3.0,
            ..CoverSettings::default()
        };
        assert_eq!(settings.measured_block_mm(), Some((150.0, 230.0, 20.0)));
        close(settings.effective_trim_width_mm(), 151.5);
        close(settings.effective_trim_height_mm(), 230.0);
        close(settings.effective_spine_width_mm(), 20.4);

        let geometry = settings.build_geometry().expect("measured softcover");
        close(geometry.trim_width_mm, 151.5);
        close(geometry.trim_height_mm, 230.0);
        close(geometry.spine_width_mm, 20.4);
        close(geometry.full_width_mm, 2.0 * 151.5 + 20.4 + 6.0);
        close(geometry.full_height_mm, 236.0);
        close(geometry.back_panel.width, 151.5);
        close(geometry.front_panel.width, 151.5);
        close(geometry.spine_panel.width, 20.4);
        close(
            (geometry.score_lines[1].a.x - geometry.score_lines[0].a.x).abs(),
            20.4,
        );
        let piece = |name: &str| {
            geometry
                .pieces
                .iter()
                .find(|piece| piece.name == name)
                .expect("piece")
        };
        close(piece("Full Wrap").width_mm, geometry.full_width_mm);
        close(piece("Spine Panel").width_mm, 20.4);

        let mut changed = settings;
        changed.sheet_count = 8_888;
        changed.swell_percent = 99.0;
        changed.paper = TextPaper::Bond28;
        let changed_geometry = changed.build_geometry().expect("still measured");
        close(changed_geometry.full_width_mm, geometry.full_width_mm);
        close(changed_geometry.full_height_mm, geometry.full_height_mm);
        close(changed_geometry.spine_width_mm, geometry.spine_width_mm);
    }

    #[test]
    fn measured_hardcover_uses_measured_block_and_editable_squares() {
        let settings = CoverSettings {
            style: CoverStyle::Hardcover,
            text_block_mode: TextBlockMode::Measured,
            measured_width_mm: 150.0,
            measured_height_mm: 230.0,
            measured_spine_mm: 20.0,
            fore_edge_allowance_mm: 3.0,
            spine_wrap_allowance_mm: 1.5,
            board: BoardPreset::Pt60,
            squares_mm: 3.5,
            hinge_gap_mm: 7.0,
            turn_in_mm: 18.0,
            ..CoverSettings::default()
        };
        let geometry = settings.build_geometry().expect("measured hardcover");
        close(geometry.trim_width_mm, 150.0);
        close(geometry.trim_height_mm, 230.0);
        close(geometry.spine_width_mm, 20.0);
        close(geometry.board_thickness_mm, 1.5);
        close(geometry.squares_mm, 3.5);
        close(geometry.back_panel.width, 145.0);
        close(geometry.back_panel.height, 237.0);
        close(geometry.spine_panel.width, 23.0);
        close(geometry.spine_panel.height, 237.0);
        close(geometry.full_width_mm, 363.0);
        close(geometry.full_height_mm, 273.0);
        let piece = |name: &str| {
            geometry
                .pieces
                .iter()
                .find(|piece| piece.name == name)
                .expect("piece")
        };
        close(piece("Front Board").width_mm, 145.0);
        close(piece("Spine Strip").width_mm, 23.0);
        close(piece("Full Cloth Wrap").width_mm, 363.0);

        let mut squares_three = settings;
        squares_three.squares_mm = 3.0;
        let geometry_three = squares_three.build_geometry().expect("squares 3 mm");
        close(geometry_three.back_panel.width, 144.5);
        close(geometry_three.back_panel.height, 236.0);
        close(geometry_three.spine_panel.width, 23.0);
    }

    #[test]
    fn older_cover_settings_default_measured_fields_and_allowances() {
        let mut value = serde_json::to_value(CoverSettings::default()).expect("serialize");
        let object = value.as_object_mut().expect("cover settings object");
        for key in [
            "text_block_mode",
            "measured_width_mm",
            "measured_height_mm",
            "measured_spine_mm",
            "fore_edge_allowance_mm",
            "spine_wrap_allowance_mm",
        ] {
            object.remove(key);
        }
        let loaded: CoverSettings = serde_json::from_value(value).expect("deserialize");
        assert_eq!(loaded.text_block_mode, TextBlockMode::Calculated);
        assert!(!loaded.is_measured_block());
        close(loaded.measured_width_mm, 148.0);
        close(loaded.measured_height_mm, 210.0);
        close(loaded.measured_spine_mm, 13.8);
        close(loaded.fore_edge_allowance_mm, 1.5);
        close(loaded.spine_wrap_allowance_mm, 0.4);

        let measured = CoverSettings {
            text_block_mode: TextBlockMode::Measured,
            measured_width_mm: 152.4,
            measured_height_mm: 228.6,
            measured_spine_mm: 18.25,
            fore_edge_allowance_mm: 2.25,
            spine_wrap_allowance_mm: 0.8,
            template_sheet: TemplateSheet::LegalPortrait,
            print_sheet: PrintSheet::LegalLandscape,
            ..CoverSettings::default()
        };
        let json = serde_json::to_string(&measured).expect("serialize measured");
        let round_trip: CoverSettings = serde_json::from_str(&json).expect("deserialize measured");
        assert_eq!(round_trip, measured);
    }

    #[test]
    fn template_and_print_sheets_include_us_legal_orientations() {
        assert_eq!(TemplateSheet::LegalPortrait.size_mm(), (215.9, 355.6));
        assert_eq!(TemplateSheet::LegalLandscape.size_mm(), (355.6, 215.9));
        assert_eq!(PrintSheet::LegalPortrait.size_mm(), Some((215.9, 355.6)));
        assert_eq!(PrintSheet::LegalLandscape.size_mm(), Some((355.6, 215.9)));
        assert_eq!(PrintSheet::LetterLandscape.size_mm(), Some((279.4, 215.9)));
        assert_eq!(PrintSheet::ALL.len(), 5);
        assert_eq!(TemplateSheet::ALL.len(), 6);
        assert_eq!(PrintSheet::CoverSize.label(), "Cover size");
        assert_eq!(PrintSheet::LetterLandscape.label(), "US Letter · landscape");
        assert_eq!(PrintSheet::LegalPortrait.label(), "US Legal · portrait");
        assert_eq!(PrintSheet::LegalLandscape.label(), "US Legal · landscape");
    }
}
