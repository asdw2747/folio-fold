use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::cover_studio::CoverStudio;
use crate::impose::{build_plan, BindingMode, DuplexFlip, ImpositionPlan, Side};
use crate::layout::{LayoutSettings, Orientation, PaperPreset, ScaleMode, Unit};
use crate::pdf::{
    existing_signature_files, export_imposed_pdf_from_source_with_cancel,
    export_imposed_pdf_with_cancel, export_signature_pdfs_from_source_with_cancel,
    export_signature_pdfs_with_cancel, paths_conflict, side_file_paths, signature_file_specs,
    ExportReport, SignatureExportReport, SourceInfo,
};
use crate::project::{self, FolioProject, ProjectCover, ProjectWorkspace};
use crate::theme;
use crate::typeset::pdf::{export_interior_pdf, write_interior_pdf};
use crate::ui::typeset::TypesetStudio;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorkspaceMode {
    #[default]
    TypesetStudio,
    TextBlockImposition,
    CoverCaseStudio,
}

impl WorkspaceMode {
    pub const ALL: [Self; 3] = [
        Self::TypesetStudio,
        Self::TextBlockImposition,
        Self::CoverCaseStudio,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::TypesetStudio => "Typeset Studio",
            Self::TextBlockImposition => "Imposition",
            Self::CoverCaseStudio => "Cover & Case Studio",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::TypesetStudio => "Typeset",
            Self::TextBlockImposition => "Imposition",
            Self::CoverCaseStudio => "Cover & case",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookImportKind {
    Epub,
    Text,
}

impl BookImportKind {
    pub const fn filters(self) -> &'static [&'static str] {
        match self {
            Self::Epub => &["epub"],
            Self::Text => &["md", "markdown", "txt", "text"],
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Epub => "Import an EPUB",
            Self::Text => "Import Markdown or plain text",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    pub mode: BindingMode,
    pub signature_pages: u32,
    pub signature_custom: bool,
    pub duplex: DuplexFlip,
    pub paper: PaperPreset,
    pub orientation: Orientation,
    pub custom_width_mm: f64,
    pub custom_height_mm: f64,
    pub scale: ScaleMode,
    pub outer_margin_mm: f64,
    pub gutter_mm: f64,
    pub creep_mm: f64,
    pub fold_lines: bool,
    pub crop_marks: bool,
    pub sequence_labels: bool,
    pub unit: Unit,
    pub separate_front_back: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: BindingMode::Booklet,
            signature_pages: 16,
            signature_custom: false,
            duplex: DuplexFlip::ShortEdge,
            paper: PaperPreset::Letter,
            orientation: Orientation::Landscape,
            custom_width_mm: 210.0,
            custom_height_mm: 297.0,
            scale: ScaleMode::Fit,
            outer_margin_mm: 10.0,
            gutter_mm: 3.0,
            creep_mm: 0.0,
            fold_lines: true,
            crop_marks: true,
            sequence_labels: true,
            unit: Unit::Millimeters,
            separate_front_back: false,
        }
    }
}

impl Settings {
    pub fn layout_settings(&self) -> LayoutSettings {
        LayoutSettings {
            paper: self.paper,
            orientation: self.orientation,
            custom_width_mm: self.custom_width_mm,
            custom_height_mm: self.custom_height_mm,
            scale: self.scale,
            outer_margin_mm: self.outer_margin_mm,
            gutter_mm: self.gutter_mm,
            creep_mm: self.creep_mm,
            fold_lines: self.fold_lines,
            crop_marks: self.crop_marks,
            sequence_labels: self.sequence_labels,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SideView {
    #[default]
    Both,
    Front,
    Back,
}

impl SideView {
    pub const ALL: [Self; 3] = [Self::Both, Self::Front, Self::Back];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Both => "Both",
            Self::Front => "Front",
            Self::Back => "Back",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewSelection {
    pub side: Side,
    pub slot: usize,
}

pub struct FolioFoldApp {
    pub(crate) ctx: egui::Context,
    pub icon_texture: egui::TextureHandle,
    pub workspace: WorkspaceMode,
    pub source: Option<SourceInfo>,
    pub source_sizes: Vec<(f64, f64)>,
    pub settings: Settings,
    pub plan: ImpositionPlan,
    pub cover: CoverStudio,
    pub typeset: TypesetStudio,
    pub typeset_exporting: bool,
    pub typeset_handoff_pending: bool,
    pub project_path: Option<PathBuf>,
    pub project_dirty: bool,
    /// UI-only rotation index for the clickable version-pill Easter eggs.
    /// This is intentionally not part of project state or undo history.
    pub codename_quote_index: usize,
    pub selected_sheet: usize,
    pub side_view: SideView,
    pub selection: Option<PreviewSelection>,
    pub zoom: f32,
    pub pan: egui::Vec2,
    pub status: String,
    pub logs: VecDeque<String>,
    pub loading: bool,
    pub exporting: bool,
    pub exporting_signatures: bool,
    pub last_export: Option<ExportReport>,
    pub last_signature_export: Option<SignatureExportReport>,
    export_cancel: Arc<AtomicBool>,
    load_rx: Option<Receiver<Result<SourceInfo, String>>>,
    export_rx: Option<Receiver<Result<ExportReport, String>>>,
    signature_export_rx: Option<Receiver<Result<SignatureExportReport, String>>>,
    typeset_export_rx: Option<Receiver<Result<(PathBuf, u64), String>>>,
    typeset_handoff_rx: Option<Receiver<Result<SourceInfo, String>>>,
}

impl FolioFoldApp {
    pub fn new(cc: &eframe::CreationContext<'_>, startup_paths: &[PathBuf]) -> Self {
        theme::apply(&cc.egui_ctx);
        let settings = Settings::default();
        crate::typeset::fonts::install_egui_fonts(&cc.egui_ctx);
        let icon = crate::icon::load_icon();
        let icon_texture = cc.egui_ctx.load_texture(
            "foliofold-app-icon",
            egui::ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            ),
            egui::TextureOptions::LINEAR,
        );
        let mut app = Self {
            ctx: cc.egui_ctx.clone(),
            icon_texture,
            workspace: WorkspaceMode::TypesetStudio,
            source: None,
            source_sizes: Vec::new(),
            plan: build_plan(settings.mode, settings.signature_pages, 0, settings.duplex),
            settings,
            cover: CoverStudio::default(),
            typeset: TypesetStudio::default(),
            typeset_exporting: false,
            typeset_handoff_pending: false,
            project_path: None,
            project_dirty: false,
            codename_quote_index: 0,
            selected_sheet: 0,
            side_view: SideView::Both,
            selection: None,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            status: "Typeset Studio ready · import a manuscript, drop a file, or open a project."
                .to_string(),
            logs: VecDeque::new(),
            loading: false,
            exporting: false,
            exporting_signatures: false,
            last_export: None,
            last_signature_export: None,
            export_cancel: Arc::new(AtomicBool::new(false)),
            load_rx: None,
            export_rx: None,
            signature_export_rx: None,
            typeset_export_rx: None,
            typeset_handoff_rx: None,
        };
        app.push_log(format!("{} ready", crate::version::version_line()));
        if let Some(path) = startup_paths.first() {
            let extension = path
                .extension()
                .and_then(|extension| extension.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if extension == "pdf" {
                app.workspace = WorkspaceMode::TextBlockImposition;
                app.start_load(path.clone());
            } else if extension == "folio" {
                app.load_project_path(path.clone());
            } else {
                app.import_typeset_path(path.clone());
            }
        }
        app
    }

    pub fn can_export(&self) -> bool {
        self.source.is_some() && !self.exporting && !self.exporting_signatures && !self.loading
    }

    pub fn can_export_signatures(&self) -> bool {
        self.source.is_some()
            && self.plan.signatures > 1
            && !self.exporting
            && !self.exporting_signatures
            && !self.loading
    }

    pub fn set_workspace(&mut self, workspace: WorkspaceMode) {
        if self.workspace == workspace {
            return;
        }
        self.workspace = workspace;
        match workspace {
            WorkspaceMode::TypesetStudio => {
                self.set_status(format!(
                    "Typeset Studio · {} pages · {} signatures",
                    self.typeset.document.total_pages,
                    self.typeset.document.signature_count()
                ));
            }
            WorkspaceMode::CoverCaseStudio => {
                if self
                    .source
                    .as_ref()
                    .is_some_and(|source| source.bytes.is_some())
                {
                    if self.cover.settings.sync_from_pdf {
                        self.apply_typeset_cover_sync();
                    } else {
                        self.cover.source_synced = false;
                    }
                } else {
                    self.cover
                        .sync_from_source(self.source.as_ref(), &self.plan);
                }
                self.set_status(format!(
                    "Cover & Case Studio · {} · spine {:.2} mm",
                    self.cover.settings.style.label(),
                    self.cover.settings.effective_spine_width_mm()
                ));
            }
            WorkspaceMode::TextBlockImposition => {
                self.set_status(format!(
                    "{} · {} pages per folded section",
                    self.settings.mode.label(),
                    self.plan.signature_pages
                ));
            }
        }
    }

    pub fn sync_cover_from_source(&mut self) {
        self.cover
            .sync_from_source(self.source.as_ref(), &self.plan);
    }

    pub fn apply_typeset_cover_sync(&mut self) {
        if self.typeset.document.pages.is_empty() {
            return;
        }
        self.cover
            .sync_from_typeset(&self.typeset.document, &self.typeset.manuscript);
    }

    pub fn mark_project_dirty(&mut self) {
        self.project_dirty = true;
    }

    fn cancel_typeset_handoff(&mut self) {
        self.typeset_handoff_rx = None;
        self.typeset_handoff_pending = false;
    }

    pub fn new_typeset_book(&mut self) {
        self.new_project();
        self.set_status("New blank Typeset Studio book.");
        self.push_log("Created a new typeset manuscript.");
    }

    pub fn new_project(&mut self) {
        self.cancel_typeset_handoff();
        self.typeset = TypesetStudio::default();
        self.source = None;
        self.source_sizes.clear();
        self.cover = CoverStudio::default();
        self.plan = build_plan(
            self.settings.mode,
            self.settings.signature_pages,
            0,
            self.settings.duplex,
        );
        self.selection = None;
        self.selected_sheet = 0;
        self.project_path = None;
        self.project_dirty = true;
        self.workspace = WorkspaceMode::TypesetStudio;
        self.set_status("New FolioFold project.");
        self.push_log("Created a new project.");
    }

    pub fn import_typeset_dialog(&mut self, kind: BookImportKind) {
        let mut dialog = rfd::FileDialog::new()
            .add_filter("Book manuscript", kind.filters())
            .set_title(kind.title());
        if let Some(project) = &self.project_path {
            if let Some(parent) = project.parent() {
                dialog = dialog.set_directory(parent);
            }
        }
        if let Some(path) = dialog.pick_file() {
            self.import_typeset_path(path);
        }
    }

    pub fn import_typeset_path(&mut self, path: PathBuf) {
        let result = std::panic::catch_unwind(|| crate::typeset::import::import_path(&path));
        match result {
            Ok(Ok(import)) => {
                self.cancel_typeset_handoff();
                self.typeset.manuscript = import.manuscript;
                self.typeset.selected_chapter = 0;
                self.typeset.spread_right = 1;
                self.typeset.controller.mark_dirty();
                self.typeset.repaginate();
                if let Some(page) = self
                    .typeset
                    .document
                    .pages
                    .iter()
                    .find(|page| page.kind == crate::typeset::PageKind::ChapterStart)
                {
                    self.typeset.spread_right = page.physical_index;
                }
                self.workspace = WorkspaceMode::TypesetStudio;
                let chapters = self.typeset.manuscript.chapters.len();
                let pages = self.typeset.document.total_pages;
                self.set_status(format!(
                    "Imported {} · {chapters} chapters · {pages} pages",
                    path.display()
                ));
                self.push_log(format!("Imported manuscript {}", path.display()));
                for warning in import.warnings {
                    self.push_log(warning);
                }
                self.project_path = None;
                self.project_dirty = true;
            }
            Ok(Err(error)) => {
                let message = format!("{error:#}");
                self.set_status(format!("Import failed: {message}"));
                self.push_log(format!("Import failed: {message}"));
                show_error_dialog("FolioFold — Import Error", &message);
            }
            Err(_) => {
                let message = format!("{} could not be imported safely.", path.display());
                self.set_status(message.clone());
                show_error_dialog("FolioFold — Import Error", &message);
            }
        }
    }

    pub fn send_typeset_to_imposition(&mut self) {
        if self.typeset_handoff_pending {
            return;
        }
        if self.typeset.controller.is_dirty() || self.typeset.is_repaginating() {
            self.typeset.repaginate();
        }
        let manuscript = self.typeset.manuscript.clone();
        let settings = self.typeset.settings.clone();
        let document = self.typeset.document.clone();
        let pages = document.total_pages;
        let title = if manuscript.title.trim().is_empty() {
            "Typeset Interior".to_string()
        } else {
            manuscript.title.clone()
        };
        let (tx, rx) = mpsc::channel();
        let context = self.ctx.clone();
        std::thread::spawn(move || {
            let result = write_interior_pdf(&manuscript, &document, &settings)
                .and_then(|bytes| {
                    crate::pdf::SourceInfo::from_pdf_bytes(bytes, title.clone(), &title)
                })
                .map_err(|error| format!("{error:#}"));
            let _ = tx.send(result);
            context.request_repaint();
        });
        self.typeset_handoff_rx = Some(rx);
        self.typeset_handoff_pending = true;
        self.set_status(format!("Building the {pages}-page typeset interior…"));
        self.push_log("Preparing in-memory typeset handoff.");
    }

    pub fn start_typeset_export_dialog(&mut self) {
        if self.typeset_exporting {
            return;
        }
        let stem = if self.typeset.manuscript.title.trim().is_empty() {
            "interior".to_string()
        } else {
            crate::pdf::sanitized_base_name(&self.typeset.manuscript.title)
        };
        let mut dialog = rfd::FileDialog::new()
            .add_filter("Interior PDF", &["pdf"])
            .set_file_name(format!("{stem}-interior.pdf"))
            .set_title("Export typeset interior PDF");
        if let Some(project) = &self.project_path {
            if let Some(parent) = project.parent() {
                dialog = dialog.set_directory(parent);
            }
        }
        if let Some(path) = dialog.save_file() {
            let path = if path.extension().is_none() {
                path.with_extension("pdf")
            } else {
                path
            };
            self.start_typeset_export_to(path);
        }
    }

    pub fn start_typeset_export_to(&mut self, path: PathBuf) {
        if self.typeset_exporting {
            return;
        }
        if self.typeset.controller.is_dirty() || self.typeset.is_repaginating() {
            self.typeset.repaginate();
        }
        let manuscript = self.typeset.manuscript.clone();
        let document = self.typeset.document.clone();
        let settings = self.typeset.settings.clone();
        let (tx, rx) = mpsc::channel();
        let context = self.ctx.clone();
        let output = path.clone();
        std::thread::spawn(move || {
            let result = export_interior_pdf(&manuscript, &document, &settings, &output)
                .map(|bytes| (output, bytes))
                .map_err(|error| format!("{error:#}"));
            let _ = tx.send(result);
            context.request_repaint();
        });
        self.typeset_export_rx = Some(rx);
        self.typeset_exporting = true;
        self.set_status(format!("Writing interior PDF to {}…", path.display()));
        self.push_log(format!("Exporting interior PDF to {}", path.display()));
    }

    pub fn create_project(&self) -> FolioProject {
        let mut project = FolioProject::new(
            self.typeset.manuscript.clone(),
            self.typeset.settings.clone(),
        );
        project.imposition = Some(self.settings.clone());
        project.workspace = match self.workspace {
            WorkspaceMode::TypesetStudio => ProjectWorkspace::Typeset,
            WorkspaceMode::TextBlockImposition => ProjectWorkspace::Imposition,
            WorkspaceMode::CoverCaseStudio => ProjectWorkspace::Cover,
        };
        project.cover = ProjectCover {
            settings: Some(self.cover.settings.clone()),
            front_art: self
                .cover
                .artwork
                .front
                .as_ref()
                .map(|image| image.path.clone()),
            back_art: self
                .cover
                .artwork
                .back
                .as_ref()
                .map(|image| image.path.clone()),
            spine_title_padding_mm: self.cover.artwork.spine_text.padding_mm,
            trim_width_mm: self.cover.settings.trim_width_mm,
            trim_height_mm: self.cover.settings.trim_height_mm,
            sheet_count: self.cover.settings.sheet_count,
            signature_count: self.cover.settings.signature_count,
            spine_title: self.cover.artwork.spine_text.text.clone(),
            spine_title_size_mm: self.cover.artwork.spine_text.size_mm,
            spine_title_color: self.cover.artwork.spine_text.color,
            spine_title_bottom_to_top: self.cover.artwork.spine_text.direction
                == crate::cover_art::SpineTextDirection::BottomToTop,
            spine_title_alignment: format!("{:?}", self.cover.artwork.spine_text.alignment),
            background: self.cover.artwork.background,
            front_title: self.cover.artwork.front_title.clone(),
            front_subtitle: self.cover.artwork.front_subtitle.clone(),
            front_author: self.cover.artwork.front_author.clone(),
            millimeter_spine: self.cover.settings.spine_formula
                == crate::cover_calc::SpineFormula::MillimeterSwell,
            swell_mm: self.cover.settings.swell_mm,
            swell_percent: self.cover.settings.swell_percent,
            sync_from_pdf: self.cover.settings.sync_from_pdf,
        };
        project.source_path = self
            .source
            .as_ref()
            .filter(|source| source.bytes.is_none())
            .map(|source| source.path.clone());
        project.selected_chapter = self.typeset.selected_chapter;
        project
    }

    pub fn save_project_dialog(&mut self) {
        if let Some(path) = self.project_path.clone() {
            self.save_project_to(path);
            return;
        }
        self.save_project_as();
    }

    pub fn save_project_as(&mut self) {
        let stem =
            crate::pdf::sanitized_base_name(if self.typeset.manuscript.title.trim().is_empty() {
                "folio-fold-project"
            } else {
                &self.typeset.manuscript.title
            });
        let mut dialog = rfd::FileDialog::new()
            .add_filter("FolioFold project", &["folio"])
            .set_file_name(format!("{stem}.folio"))
            .set_title("Save FolioFold project");
        if let Some(path) = &self.project_path {
            if let Some(parent) = path.parent() {
                dialog = dialog.set_directory(parent);
            }
        }
        if let Some(path) = dialog.save_file() {
            let path = if path.extension().is_none() {
                path.with_extension("folio")
            } else {
                path
            };
            self.save_project_to(path);
        }
    }

    pub fn save_project_to(&mut self, path: PathBuf) {
        let project = self.create_project();
        match project::save(&path, &project) {
            Ok(()) => {
                self.project_path = Some(path.clone());
                self.project_dirty = false;
                self.set_status(format!("Saved {}", path.display()));
                self.push_log(format!("Saved project {}", path.display()));
            }
            Err(error) => {
                let message = format!("{error:#}");
                self.set_status(format!("Project save failed: {message}"));
                show_error_dialog("FolioFold — Project Save", &message);
            }
        }
    }

    pub fn open_project_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .add_filter("FolioFold project", &["folio"])
            .set_title("Open FolioFold project");
        if let Some(path) = &self.project_path {
            if let Some(parent) = path.parent() {
                dialog = dialog.set_directory(parent);
            }
        }
        if let Some(path) = dialog.pick_file() {
            self.load_project_path(path);
        }
    }

    pub fn load_project_path(&mut self, path: PathBuf) {
        match project::load(&path) {
            Ok(project) => {
                self.cancel_typeset_handoff();
                self.source = None;
                self.source_sizes.clear();
                self.selection = None;
                self.selected_sheet = 0;
                self.zoom = 1.0;
                self.pan = egui::Vec2::ZERO;
                self.typeset.manuscript = project.manuscript;
                self.typeset.settings = project.typeset;
                if let Some(imposition) = project.imposition.clone() {
                    self.settings = imposition;
                    self.rebuild_plan();
                }
                self.typeset.selected_chapter = project
                    .selected_chapter
                    .min(self.typeset.manuscript.chapters.len().saturating_sub(1));
                self.typeset.spread_right = 1;
                self.typeset.controller.mark_dirty();
                self.typeset.repaginate();
                let cover = project.cover;
                if let Some(settings) = cover.settings.clone() {
                    self.cover.settings = settings;
                } else {
                    self.cover.settings = crate::cover_calc::CoverSettings {
                        trim_width_mm: cover.trim_width_mm,
                        trim_height_mm: cover.trim_height_mm,
                        sheet_count: cover.sheet_count.max(1),
                        signature_count: cover.signature_count.max(1),
                        spine_formula: if cover.millimeter_spine {
                            crate::cover_calc::SpineFormula::MillimeterSwell
                        } else {
                            crate::cover_calc::SpineFormula::PercentSwell
                        },
                        swell_mm: cover.swell_mm,
                        swell_percent: cover.swell_percent,
                        sync_from_pdf: cover.sync_from_pdf,
                        ..crate::cover_calc::CoverSettings::default()
                    };
                }
                let synced_title = if cover.front_title.trim().is_empty() {
                    cover.spine_title.clone()
                } else {
                    cover.front_title.clone()
                };
                self.cover.artwork.spine_text.text = cover.spine_title;
                self.cover.artwork.spine_text.size_mm = cover.spine_title_size_mm;
                self.cover.artwork.spine_text.color = cover.spine_title_color;
                self.cover.artwork.spine_text.padding_mm = cover.spine_title_padding_mm;
                self.cover.artwork.spine_text.direction = if cover.spine_title_bottom_to_top {
                    crate::cover_art::SpineTextDirection::BottomToTop
                } else {
                    crate::cover_art::SpineTextDirection::TopToBottom
                };
                self.cover.artwork.spine_text.alignment = match cover.spine_title_alignment.as_str()
                {
                    "Start" => crate::cover_art::SpineTextAlign::Start,
                    "End" => crate::cover_art::SpineTextAlign::End,
                    _ => crate::cover_art::SpineTextAlign::Center,
                };
                self.cover.artwork.background = cover.background;
                self.cover.artwork.front_title = cover.front_title.clone();
                self.cover.artwork.front_subtitle = cover.front_subtitle;
                self.cover.artwork.front_author = cover.front_author;
                self.cover.last_synced_title = synced_title;
                self.cover.queue_artwork(cover.front_art, cover.back_art);
                self.ctx.request_repaint();
                self.workspace = match project.workspace {
                    ProjectWorkspace::Typeset => WorkspaceMode::TypesetStudio,
                    ProjectWorkspace::Imposition => WorkspaceMode::TextBlockImposition,
                    ProjectWorkspace::Cover => WorkspaceMode::CoverCaseStudio,
                };
                self.project_path = Some(path.clone());
                self.project_dirty = false;
                if project.workspace != ProjectWorkspace::Typeset {
                    if let Some(source_path) = project.source_path.filter(|path| path.exists()) {
                        self.start_load(source_path);
                    } else if let Ok(bytes) = write_interior_pdf(
                        &self.typeset.manuscript,
                        &self.typeset.document,
                        &self.typeset.settings,
                    ) {
                        let title = self.typeset.manuscript.title.clone();
                        match crate::pdf::SourceInfo::from_pdf_bytes(bytes, title.clone(), &title) {
                            Ok(source) => {
                                self.source_sizes = source.page_sizes();
                                self.source = Some(source);
                                self.rebuild_plan();
                            }
                            Err(error) => {
                                let message = format!(
                                    "Project interior PDF could not be handed to imposition: {error:#}"
                                );
                                self.push_log(message.clone());
                                self.set_status(message);
                            }
                        }
                    } else if let Err(error) = write_interior_pdf(
                        &self.typeset.manuscript,
                        &self.typeset.document,
                        &self.typeset.settings,
                    ) {
                        let message =
                            format!("Project interior PDF could not be regenerated: {error:#}");
                        self.push_log(message.clone());
                        self.set_status(message);
                    }
                }
                self.set_status(format!(
                    "Opened {} · {} pages",
                    path.display(),
                    self.typeset.document.total_pages
                ));
                self.push_log(format!("Opened project {}", path.display()));
            }
            Err(error) => {
                let message = format!("{error:#}");
                self.set_status(format!("Could not open project: {message}"));
                show_error_dialog("FolioFold — Project Open", &message);
            }
        }
    }

    pub fn current_sheet(&self) -> Option<&crate::impose::PhysicalSheet> {
        self.plan.sheets.get(self.selected_sheet)
    }

    /// Current release-pill Easter egg quote. This is transient UI state and
    /// never touches project dirty tracking or the typeset undo history.
    pub fn codename_quote(&self) -> &'static str {
        let index = self.codename_quote_index % crate::version::EASTER_EGG_QUOTES.len();
        crate::version::EASTER_EGG_QUOTES[index]
    }

    /// Advance the release-pill Easter egg without marking the project dirty.
    pub fn cycle_codename_quote(&mut self) {
        let current = self.codename_quote_index % crate::version::EASTER_EGG_QUOTES.len();
        self.codename_quote_index = crate::version::next_quote_index(current);
    }

    pub fn set_status(&mut self, status: impl Into<String>) {
        self.status = status.into();
    }

    pub fn push_log(&mut self, message: impl Into<String>) {
        self.logs.push_back(message.into());
        while self.logs.len() > 200 {
            self.logs.pop_front();
        }
    }

    pub fn set_mode(&mut self, mode: BindingMode) {
        if self.settings.mode == mode {
            return;
        }
        self.settings.mode = mode;
        self.settings.orientation = if mode.prefers_landscape() {
            Orientation::Landscape
        } else {
            Orientation::Portrait
        };
        self.selected_sheet = 0;
        self.selection = None;
        self.rebuild_plan();
        self.set_status(format!(
            "{} · {} pages per folded section",
            mode.label(),
            self.plan.signature_pages
        ));
    }

    pub fn set_duplex(&mut self, duplex: DuplexFlip) {
        if self.settings.duplex == duplex {
            return;
        }
        self.settings.duplex = duplex;
        self.rebuild_plan();
    }

    pub fn rebuild_plan(&mut self) {
        let pages = self
            .source
            .as_ref()
            .map(|source| source.page_count() as u32)
            .unwrap_or(0);
        self.plan = build_plan(
            self.settings.mode,
            self.settings.signature_pages,
            pages,
            self.settings.duplex,
        );
        if self.plan.sheets.is_empty() {
            self.selected_sheet = 0;
            self.selection = None;
        } else {
            self.selected_sheet = self.selected_sheet.min(self.plan.sheets.len() - 1);
        }
        if self.zoom <= 0.0 {
            self.zoom = 1.0;
        }
        if self.workspace == WorkspaceMode::CoverCaseStudio
            && !self
                .source
                .as_ref()
                .is_some_and(|source| source.bytes.is_some())
        {
            self.cover
                .sync_from_source(self.source.as_ref(), &self.plan);
        }
    }

    pub fn open_pdf_dialog(&mut self) {
        if self.loading {
            self.set_status("A PDF is already loading.");
            return;
        }
        let mut dialog = rfd::FileDialog::new()
            .add_filter("PDF documents", &["pdf"])
            .set_title("Open a PDF to impose");
        if let Some(source) = &self.source {
            if let Some(parent) = source.path.parent() {
                dialog = dialog.set_directory(parent);
            }
        }
        if let Some(path) = dialog.pick_file() {
            self.start_load(path);
        }
    }

    pub fn start_load(&mut self, path: PathBuf) {
        self.cancel_typeset_handoff();
        if self.loading {
            self.set_status("A PDF is already loading.");
            return;
        }
        if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_none_or(|extension| !extension.eq_ignore_ascii_case("pdf"))
        {
            let message = format!("{} is not a PDF file.", path.display());
            self.set_status(message.clone());
            self.push_log(message.clone());
            show_error_dialog("FolioFold — Unsupported File", &message);
            return;
        }
        let (tx, rx) = mpsc::channel();
        let context = self.ctx.clone();
        let thread_path = path.clone();
        std::thread::spawn(move || {
            let result = SourceInfo::load(&thread_path).map_err(|error| format!("{error:#}"));
            let _ = tx.send(result);
            context.request_repaint();
        });
        self.load_rx = Some(rx);
        self.loading = true;
        self.last_export = None;
        self.last_signature_export = None;
        self.set_status(format!("Reading {}…", path.display()));
        self.push_log(format!("Reading {}", path.display()));
    }

    pub fn clear_source(&mut self) {
        self.cancel_typeset_handoff();
        self.source = None;
        self.source_sizes.clear();
        self.selection = None;
        self.selected_sheet = 0;
        self.zoom = 1.0;
        self.pan = egui::Vec2::ZERO;
        self.last_export = None;
        self.last_signature_export = None;
        self.cover.on_source_cleared();
        self.rebuild_plan();
        self.set_status("Source cleared. Drop a PDF to begin again.");
    }

    pub fn start_export(&mut self) {
        let Some(source) = &self.source else {
            self.set_status("Open a PDF before exporting.");
            return;
        };
        if self.exporting || self.exporting_signatures || self.loading {
            return;
        }
        let stem = source
            .path
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or_else(|| "folio-fold".to_string());
        let mut dialog = rfd::FileDialog::new()
            .add_filter("Imposed PDF", &["pdf"])
            .set_file_name(format!("{stem}-imposed.pdf"))
            .set_title("Export imposed PDF");
        if let Some(parent) = source.path.parent() {
            dialog = dialog.set_directory(parent);
        }
        let Some(path) = dialog.save_file() else {
            return;
        };
        let path = if path.extension().is_none() {
            path.with_extension("pdf")
        } else {
            path
        };
        if paths_conflict(&path, &source.path) {
            show_error_dialog(
                "FolioFold — Export",
                "Choose an output name different from the source PDF.",
            );
            return;
        }
        self.start_export_to(path);
    }

    pub fn start_signature_export(&mut self) {
        let Some(source) = &self.source else {
            self.set_status("Open a PDF before exporting.");
            return;
        };
        if !self.can_export_signatures() {
            self.set_status("A separate-signature export needs at least two signatures.");
            return;
        }
        let mut dialog = rfd::FileDialog::new().set_title("Choose a folder for signature PDFs");
        if let Some(parent) = source.path.parent() {
            dialog = dialog.set_directory(parent);
        }
        let Some(directory) = dialog.pick_folder() else {
            return;
        };
        self.start_signature_export_to(directory);
    }

    pub fn start_signature_export_to(&mut self, directory: PathBuf) {
        if !self.can_export_signatures() {
            self.set_status("A separate-signature export needs at least two signatures.");
            return;
        }
        let Some(source) = self.source.clone() else {
            return;
        };
        let specs = signature_file_specs(&source.path, &source.title, &self.plan, &directory);
        let existing = existing_signature_files(&specs);
        let overwrite = !existing.is_empty();
        if overwrite {
            let examples = existing
                .iter()
                .take(3)
                .map(|path| path.file_name().unwrap_or_default().to_string_lossy())
                .collect::<Vec<_>>()
                .join("\n");
            let extra = if existing.len() > 3 { "\n…" } else { "" };
            let confirmed = rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title("FolioFold — Existing Signature PDFs")
                .set_description(format!(
                    "{} signature PDF(s) already exist in {}:\n\n{examples}{extra}\n\nOverwrite them?",
                    existing.len(),
                    directory.display()
                ))
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                == rfd::MessageDialogResult::Yes;
            if !confirmed {
                self.set_status("Separate signature export cancelled; existing files were kept.");
                return;
            }
        }

        let export_settings = crate::pdf::ExportSettings {
            mode: self.settings.mode,
            signature_pages: self.settings.signature_pages,
            duplex: self.settings.duplex,
            layout: self.settings.layout_settings(),
            separate_front_back: false,
            source_fingerprint: source.fingerprint.clone(),
        };
        self.export_cancel.store(false, Ordering::Relaxed);
        let cancel = Arc::clone(&self.export_cancel);
        let (tx, rx) = mpsc::channel();
        let context = self.ctx.clone();
        let output_dir = directory.clone();
        std::thread::spawn(move || {
            let result = if source.bytes.is_some() {
                export_signature_pdfs_from_source_with_cancel(
                    &source,
                    &output_dir,
                    &export_settings,
                    overwrite,
                    cancel,
                )
            } else {
                export_signature_pdfs_with_cancel(
                    &source.path,
                    &output_dir,
                    &export_settings,
                    overwrite,
                    cancel,
                )
            }
            .map_err(|error| format!("{error:#}"));
            let _ = tx.send(result);
            context.request_repaint();
        });
        self.signature_export_rx = Some(rx);
        self.exporting_signatures = true;
        self.set_status(format!(
            "Building {} standalone signature PDFs…",
            self.plan.signatures
        ));
        self.push_log(format!(
            "Exporting {} signature PDF(s) to {}",
            self.plan.signatures,
            directory.display()
        ));
    }

    pub fn cancel_export(&mut self) {
        if self.exporting || self.exporting_signatures {
            self.export_cancel.store(true, Ordering::Relaxed);
            self.set_status(if self.exporting_signatures {
                "Cancelling export after the current signature…"
            } else {
                "Cancelling export after the current sheet…"
            });
            self.push_log("Export cancellation requested.");
        }
    }

    pub fn start_export_to(&mut self, path: PathBuf) {
        if !self.can_export() {
            self.set_status("Open a PDF before exporting.");
            return;
        }
        let Some(source) = self.source.clone() else {
            return;
        };
        if paths_conflict(&source.path, &path) {
            show_error_dialog(
                "FolioFold — Export",
                "Choose an output name different from the source PDF.",
            );
            return;
        }
        if self.settings.separate_front_back {
            let (fronts, backs) = side_file_paths(&path);
            if paths_conflict(&source.path, &fronts) || paths_conflict(&source.path, &backs) {
                show_error_dialog(
                    "FolioFold — Front/Back Export",
                    &format!(
                        "The generated front/back files would overwrite the source PDF:\n\n{}\n{}\n\nChoose a different output name.",
                        fronts.display(),
                        backs.display()
                    ),
                );
                return;
            }
            let existing = [&fronts, &backs]
                .into_iter()
                .filter(|side| side.exists())
                .map(|side| side.display().to_string())
                .collect::<Vec<_>>();
            if !existing.is_empty() {
                let confirmed = rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Warning)
                    .set_title("FolioFold — Existing Front/Back PDFs")
                    .set_description(format!(
                        "These side files already exist and will be replaced:\n\n{}\n\nContinue?",
                        existing.join("\n")
                    ))
                    .set_buttons(rfd::MessageButtons::YesNo)
                    .show()
                    == rfd::MessageDialogResult::Yes;
                if !confirmed {
                    self.set_status("Export cancelled; existing front/back files were kept.");
                    return;
                }
            }
        }
        let export_settings = crate::pdf::ExportSettings {
            mode: self.settings.mode,
            signature_pages: self.settings.signature_pages,
            duplex: self.settings.duplex,
            layout: self.settings.layout_settings(),
            separate_front_back: self.settings.separate_front_back,
            source_fingerprint: self
                .source
                .as_ref()
                .and_then(|source| source.fingerprint.clone()),
        };
        self.export_cancel.store(false, Ordering::Relaxed);
        let cancel = Arc::clone(&self.export_cancel);
        let (tx, rx) = mpsc::channel();
        let context = self.ctx.clone();
        let output = path.clone();
        std::thread::spawn(move || {
            let result = if source.bytes.is_some() {
                export_imposed_pdf_from_source_with_cancel(
                    &source,
                    &output,
                    &export_settings,
                    cancel,
                )
            } else {
                export_imposed_pdf_with_cancel(&source.path, &output, &export_settings, cancel)
            }
            .map_err(|error| format!("{error:#}"));
            let _ = tx.send(result);
            context.request_repaint();
        });
        self.export_rx = Some(rx);
        self.exporting = true;
        self.set_status(format!(
            "Building {} physical sheets…",
            self.plan.sheets.len()
        ));
        self.push_log(format!(
            "Exporting {} sheet(s) to {}",
            self.plan.sheets.len(),
            path.display()
        ));
    }

    fn poll_workers(&mut self) {
        self.cover.poll(&self.ctx);
        let cover_events = self.cover.take_events();
        if let Some(status) = cover_events.status {
            self.set_status(status);
        }
        for log in cover_events.logs {
            self.push_log(log);
        }
        if let Some(error) = cover_events.error {
            show_error_dialog("FolioFold — Cover Studio", &error);
        }

        let load_result = self.load_rx.as_ref().map(Receiver::try_recv);
        match load_result {
            Some(Ok(Ok(source))) => {
                self.load_rx = None;
                self.loading = false;
                self.source_sizes = source.page_sizes();
                let page_count = source.page_count();
                let title = source.title.clone();
                let version = source.pdf_version.clone();
                self.source = Some(source);
                self.selected_sheet = 0;
                self.selection = None;
                self.zoom = 1.0;
                self.pan = egui::Vec2::ZERO;
                self.last_signature_export = None;
                self.rebuild_plan();
                self.set_status(format!(
                    "Loaded {title} · {page_count} pages · {} physical sheets",
                    self.plan.sheets.len()
                ));
                self.push_log(format!(
                    "Loaded {title} ({page_count} pages, PDF {version})"
                ));
            }
            Some(Ok(Err(error))) => {
                self.load_rx = None;
                self.loading = false;
                self.set_status(format!("Could not load PDF: {error}"));
                self.push_log(format!("Load failed: {error}"));
                show_error_dialog("FolioFold — PDF Error", &error);
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.load_rx = None;
                self.loading = false;
                self.set_status("The PDF loader stopped unexpectedly.");
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let export_result = self.export_rx.as_ref().map(Receiver::try_recv);
        match export_result {
            Some(Ok(Ok(report))) => {
                self.export_rx = None;
                self.exporting = false;
                let warnings = report.warnings.clone();
                self.set_status(format!(
                    "Exported {} sheets ({} PDF pages) to {}",
                    report.sheets,
                    report.output_pages,
                    report.combined_path.display()
                ));
                self.push_log(format!(
                    "Wrote {} ({} bytes) in {} ms",
                    report.combined_path.display(),
                    report.bytes,
                    report.duration_ms
                ));
                if let Some(fronts) = &report.fronts_path {
                    self.push_log(format!("Wrote {}", fronts.display()));
                }
                if let Some(backs) = &report.backs_path {
                    self.push_log(format!("Wrote {}", backs.display()));
                }
                for warning in warnings {
                    self.push_log(warning);
                }
                self.last_export = Some(report);
            }
            Some(Ok(Err(error))) => {
                self.export_rx = None;
                self.exporting = false;
                if error.contains("Export cancelled") {
                    self.set_status(
                        "Export cancelled. Any completed output files were kept; no partial file was written.",
                    );
                    self.push_log("Export cancelled; completed outputs were kept.");
                } else {
                    self.set_status(format!("Export failed: {error}"));
                    self.push_log(format!("Export failed: {error}"));
                    show_error_dialog("FolioFold — Export Error", &error);
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.export_rx = None;
                self.exporting = false;
                self.set_status("The export worker stopped unexpectedly.");
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let signature_result = self.signature_export_rx.as_ref().map(Receiver::try_recv);
        match signature_result {
            Some(Ok(Ok(report))) => {
                self.signature_export_rx = None;
                self.exporting_signatures = false;
                let warnings = report.warnings.clone();
                self.set_status(format!(
                    "Exported {} signature PDFs to {}",
                    report.signatures,
                    report.directory.display()
                ));
                self.push_log(format!(
                    "Wrote {} signature PDF(s), {} sheet(s), {} bytes in {} ms",
                    report.signatures, report.sheets, report.bytes, report.duration_ms
                ));
                for file in &report.files {
                    self.push_log(format!("Wrote {}", file.display()));
                }
                for warning in warnings {
                    self.push_log(warning);
                }
                self.last_signature_export = Some(report);
            }
            Some(Ok(Err(error))) => {
                self.signature_export_rx = None;
                self.exporting_signatures = false;
                if error.contains("Export cancelled") {
                    self.set_status("Signature export cancelled. Completed files were kept.");
                    self.push_log("Signature export cancelled.");
                } else {
                    self.set_status(format!("Signature export failed: {error}"));
                    self.push_log(format!("Signature export failed: {error}"));
                    show_error_dialog("FolioFold — Signature Export Error", &error);
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.signature_export_rx = None;
                self.exporting_signatures = false;
                self.set_status("The signature export worker stopped unexpectedly.");
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let typeset_result = self.typeset_export_rx.as_ref().map(Receiver::try_recv);
        match typeset_result {
            Some(Ok(Ok((path, bytes)))) => {
                self.typeset_export_rx = None;
                self.typeset_exporting = false;
                self.set_status(format!("Exported interior PDF to {}", path.display()));
                self.push_log(format!("Wrote {} ({} bytes)", path.display(), bytes));
            }
            Some(Ok(Err(error))) => {
                self.typeset_export_rx = None;
                self.typeset_exporting = false;
                self.set_status(format!("Interior PDF export failed: {error}"));
                self.push_log(format!("Interior PDF export failed: {error}"));
                show_error_dialog("FolioFold — Interior PDF", &error);
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.typeset_export_rx = None;
                self.typeset_exporting = false;
                self.set_status("The interior PDF worker stopped unexpectedly.");
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let handoff_result = self.typeset_handoff_rx.as_ref().map(Receiver::try_recv);
        match handoff_result {
            Some(Ok(Ok(source))) => {
                self.typeset_handoff_rx = None;
                self.typeset_handoff_pending = false;
                let pages = source.page_count();
                self.source_sizes = source.page_sizes();
                self.source = Some(source);
                self.selected_sheet = 0;
                self.selection = None;
                self.zoom = 1.0;
                self.pan = egui::Vec2::ZERO;
                self.rebuild_plan();
                if self.cover.settings.sync_from_pdf {
                    self.apply_typeset_cover_sync();
                }
                self.workspace = WorkspaceMode::TextBlockImposition;
                self.project_dirty = true;
                self.set_status(format!(
                    "Typeset interior sent to imposition · {pages} pages · {} physical sheets",
                    self.plan.sheets.len()
                ));
                self.push_log(format!(
                    "Handed {pages} typeset pages to imposition in memory"
                ));
            }
            Some(Ok(Err(error))) => {
                self.typeset_handoff_rx = None;
                self.typeset_handoff_pending = false;
                self.set_status(format!("Typeset handoff failed: {error}"));
                self.push_log(format!("Typeset handoff failed: {error}"));
                show_error_dialog("FolioFold — Typeset Handoff", &error);
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.typeset_handoff_rx = None;
                self.typeset_handoff_pending = false;
                self.set_status("The typeset handoff worker stopped unexpectedly.");
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }
    }

    fn handle_os_drop(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        if dropped.len() > 1 {
            self.push_log(format!(
                "Dropped {} files; FolioFold reads one source at a time.",
                dropped.len()
            ));
        }
        if let Some(path) = dropped.into_iter().next() {
            let extension = path
                .extension()
                .and_then(|extension| extension.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            match extension.as_str() {
                "pdf" => {
                    if self.workspace == WorkspaceMode::TypesetStudio {
                        self.workspace = WorkspaceMode::TextBlockImposition;
                    }
                    self.start_load(path);
                }
                "epub" | "md" | "markdown" | "mdown" | "mkd" | "txt" | "text" => {
                    self.import_typeset_path(path);
                }
                "folio" => self.load_project_path(path),
                _ => {
                    let message = format!(
                        "{} is not a PDF, EPUB, Markdown, text, or FolioFold project.",
                        path.display()
                    );
                    self.set_status(message.clone());
                    self.push_log(message);
                }
            }
        }
    }
}

impl eframe::App for FolioFoldApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        crate::clipboard::synthesize_paste_event(&ctx);
        self.typeset.tick();
        self.poll_workers();
        self.handle_os_drop(&ctx);

        egui::Panel::top("folio-fold-header")
            .exact_size(64.0)
            .show(ui, |ui| crate::ui::header(self, ui));
        egui::Panel::top("folio-fold-workspace")
            .exact_size(44.0)
            .show(ui, |ui| crate::ui::workspace_bar(self, ui));
        let cover_before = (self.workspace == WorkspaceMode::CoverCaseStudio)
            .then(|| cover_project_snapshot(&self.cover));
        let before = self.settings.clone();
        egui::Panel::bottom("folio-fold-status")
            .exact_size(30.0)
            .show(ui, |ui| crate::ui::status_bar(self, ui));
        let (left_width, right_width) = if self.workspace == WorkspaceMode::TypesetStudio {
            (356.0, 310.0)
        } else {
            (296.0, 304.0)
        };
        egui::Panel::left("folio-fold-controls")
            .resizable(false)
            .exact_size(left_width)
            .show(ui, |ui| crate::ui::left_panel(self, ui));
        if self.settings != before {
            self.rebuild_plan();
        }
        egui::Panel::right("folio-fold-summary")
            .resizable(false)
            .exact_size(right_width)
            .show(ui, |ui| crate::ui::right_panel(self, ui));
        let before_preview = self.settings.clone();
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ui, |ui| crate::ui::preview_panel(self, ui));
        if self.settings != before_preview {
            self.rebuild_plan();
            ctx.request_repaint();
        }

        if let Some(before) = cover_before {
            if before != cover_project_snapshot(&self.cover) {
                self.project_dirty = true;
            }
        }
        crate::ui::drag_overlay(&ctx, self.workspace);
        if self.loading
            || self.exporting
            || self.exporting_signatures
            || self.typeset_exporting
            || self.typeset_handoff_pending
            || self.typeset.is_repaginating()
            || self.cover.is_busy()
        {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if self.typeset.controller.is_dirty() || self.typeset.is_repaginating() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }
}

fn cover_project_snapshot(
    cover: &CoverStudio,
) -> (
    crate::cover_calc::CoverSettings,
    crate::cover_art::SpineTextStyle,
    [u8; 3],
    String,
    String,
    String,
) {
    (
        cover.settings.clone(),
        cover.artwork.spine_text.clone(),
        cover.artwork.background,
        cover.artwork.front_title.clone(),
        cover.artwork.front_subtitle.clone(),
        cover.artwork.front_author.clone(),
    )
}

pub fn show_error_dialog(title: &str, message: &str) {
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(message)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}
