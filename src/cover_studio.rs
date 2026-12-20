//! UI-independent Cover & Case Studio state, workers, and source syncing.

use std::mem;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

use eframe::egui;

use crate::cover_art::{load_cover_image, CoverArtwork, DecodedImage};
use crate::cover_calc::{CoverGeometry, CoverSettings, CoverStyle, SpineFormula};
use crate::cover_export::{
    export_print_pdf, export_print_png, export_template_pdf, template_page_count, CoverExportKind,
    CoverExportReport,
};
use crate::impose::ImpositionPlan;
use crate::pdf::{paths_conflict, sanitized_base_name, SourceInfo};
use crate::typeset::{BookManuscript, TypesetDocument};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtSlot {
    Front,
    Back,
}

impl ArtSlot {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Front => "Front cover",
            Self::Back => "Back cover",
        }
    }

    pub const fn texture_name(self) -> &'static str {
        match self {
            Self::Front => "folio-cover-front",
            Self::Back => "folio-cover-back",
        }
    }
}

#[derive(Default)]
pub struct CoverEvents {
    pub status: Option<String>,
    pub logs: Vec<String>,
    pub error: Option<String>,
}

type ArtLoadResult = (ArtSlot, Result<Arc<DecodedImage>, String>);

pub struct CoverStudio {
    pub settings: CoverSettings,
    pub artwork: CoverArtwork,
    pub front_texture: Option<egui::TextureHandle>,
    pub back_texture: Option<egui::TextureHandle>,
    pub zoom: f32,
    pub pan: egui::Vec2,
    pub show_callouts: bool,
    pub preview_trim_marks: bool,
    pub last_export: Option<CoverExportReport>,
    /// Title last auto-populated into the spine so a later typeset title change
    /// can update it without overwriting a hand-edited spine title.
    pub last_synced_title: String,
    pub exporting: bool,
    pub loading_art: Option<ArtSlot>,
    pub source_synced: bool,
    art_rx: Option<Receiver<ArtLoadResult>>,
    pending_artwork: Vec<(ArtSlot, PathBuf)>,
    export_rx: Option<Receiver<Result<CoverExportReport, String>>>,
    pending_status: Option<String>,
    pending_logs: Vec<String>,
    pending_error: Option<String>,
}

impl Default for CoverStudio {
    fn default() -> Self {
        Self {
            settings: CoverSettings::default(),
            artwork: CoverArtwork::default(),
            front_texture: None,
            back_texture: None,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            show_callouts: true,
            preview_trim_marks: true,
            last_export: None,
            last_synced_title: String::new(),
            exporting: false,
            loading_art: None,
            source_synced: false,
            art_rx: None,
            pending_artwork: Vec::new(),
            export_rx: None,
            pending_status: None,
            pending_logs: Vec::new(),
            pending_error: None,
        }
    }
}

impl CoverStudio {
    pub fn geometry(&self) -> Result<CoverGeometry, String> {
        self.settings.build_geometry()
    }

    pub fn is_busy(&self) -> bool {
        self.exporting || self.loading_art.is_some()
    }

    pub fn take_events(&mut self) -> CoverEvents {
        CoverEvents {
            status: self.pending_status.take(),
            logs: mem::take(&mut self.pending_logs),
            error: self.pending_error.take(),
        }
    }

    pub fn sync_from_source(&mut self, source: Option<&SourceInfo>, plan: &ImpositionPlan) {
        if self.settings.is_measured_block() {
            self.source_synced = false;
            return;
        }
        if !self.settings.sync_from_pdf {
            self.source_synced = false;
            return;
        }
        let Some(source) = source else {
            self.source_synced = false;
            return;
        };
        let mut synced = false;
        if let Some((width_pt, height_pt)) = source.representative_page_size() {
            self.settings.trim_width_mm = width_pt / crate::layout::PT_PER_MM;
            self.settings.trim_height_mm = height_pt / crate::layout::PT_PER_MM;
            synced = true;
        }
        if !plan.sheets.is_empty() {
            // A text-block leaf carries two pages; the spine formula works in
            // leaves, not physical imposition sheets.
            self.settings.sheet_count = plan.padded_pages.div_ceil(2).max(1);
            synced = true;
        }
        if plan.signatures > 0 {
            self.settings.signature_count = plan.signatures;
            synced = true;
        }
        if !synced {
            self.source_synced = false;
            return;
        }
        self.source_synced = true;
        self.pending_status = Some(format!(
            "Cover synced: {:.1} x {:.1} mm trim · {} sheets · {} signature{}",
            self.settings.trim_width_mm,
            self.settings.trim_height_mm,
            self.settings.sheet_count,
            self.settings.signature_count,
            if self.settings.signature_count == 1 {
                ""
            } else {
                "s"
            }
        ));
    }

    /// Automatic Typeset Studio handoff. Trim, leaf count, signature count,
    /// spine thickness, and the title/subtitle/author metadata all follow the
    /// active manuscript. Cover layout and print exports are untouched.
    pub fn sync_from_typeset(&mut self, document: &TypesetDocument, manuscript: &BookManuscript) {
        self.settings.trim_width_mm = document.trim_width_mm;
        self.settings.trim_height_mm = document.trim_height_mm;
        self.settings.sheet_count = document.total_pages.div_ceil(2).max(1);
        self.settings.signature_count = document.signature_count().max(1);
        self.settings.spine_formula = SpineFormula::MillimeterSwell;
        let front = &manuscript.front_matter;
        let title = if !front.title.trim().is_empty() {
            front.title.clone()
        } else if !manuscript.title.trim().is_empty() {
            manuscript.title.clone()
        } else {
            document.title.clone()
        };
        let subtitle = if !front.subtitle.trim().is_empty() {
            front.subtitle.clone()
        } else {
            manuscript.subtitle.clone()
        };
        let author = if !front.author.trim().is_empty() {
            front.author.clone()
        } else {
            manuscript.author.clone()
        };
        self.artwork.front_title = title.clone();
        self.artwork.front_subtitle = subtitle;
        self.artwork.front_author = author;
        if !title.trim().is_empty()
            && (self.artwork.spine_text.text.trim().is_empty()
                || self.artwork.spine_text.text == self.last_synced_title)
        {
            self.artwork.spine_text.text = title.clone();
        }
        self.last_synced_title = title;
        self.source_synced = !self.settings.is_measured_block();
        if self.settings.is_measured_block() {
            self.pending_status = Some(format!(
                "Typeset metadata synced · measured {:.1} x {:.1} x {:.2} mm text block · {} pages",
                self.settings.measured_width_mm,
                self.settings.measured_height_mm,
                self.settings.measured_spine_mm,
                document.total_pages
            ));
        } else {
            self.pending_status = Some(format!(
                "Typeset synced: {:.1} x {:.1} mm trim · {} pages · {} leaves · spine {:.2} mm",
                self.settings.trim_width_mm,
                self.settings.trim_height_mm,
                document.total_pages,
                self.settings.sheet_count,
                self.settings.spine_width_mm()
            ));
        }
    }

    /// Restore cover artwork paths from a project. The images are loaded one
    /// at a time through the normal asynchronous cover-art loader.
    pub fn queue_artwork(&mut self, front: Option<PathBuf>, back: Option<PathBuf>) {
        self.art_rx = None;
        self.loading_art = None;
        self.pending_artwork.clear();
        self.artwork.front = None;
        self.artwork.back = None;
        self.front_texture = None;
        self.back_texture = None;
        if let Some(path) = back {
            self.pending_artwork.push((ArtSlot::Back, path));
        }
        if let Some(path) = front {
            self.pending_artwork.push((ArtSlot::Front, path));
        }
    }

    pub fn on_source_cleared(&mut self) {
        self.source_synced = false;
    }

    pub fn swap_trim(&mut self) {
        if self.settings.is_measured_block() {
            mem::swap(
                &mut self.settings.measured_width_mm,
                &mut self.settings.measured_height_mm,
            );
            self.source_synced = false;
            self.pending_status = Some("Measured width/height swapped.".to_string());
            return;
        }
        mem::swap(
            &mut self.settings.trim_width_mm,
            &mut self.settings.trim_height_mm,
        );
        // Swapping is a manual override. Keeping sync enabled would make the
        // swapped values read-only and would silently revert on the next sync.
        self.settings.sync_from_pdf = false;
        self.source_synced = false;
        self.pending_status = Some("Trim width/height swapped; PDF sync disabled.".to_string());
    }

    pub fn set_style(&mut self, style: CoverStyle) {
        self.settings.style = style;
    }

    pub fn open_art_dialog(
        &mut self,
        slot: ArtSlot,
        context: &egui::Context,
        initial_directory: Option<&Path>,
    ) {
        if self.loading_art.is_some() {
            self.pending_status = Some("A cover image is already loading.".to_string());
            return;
        }
        let mut dialog = rfd::FileDialog::new()
            .add_filter("Cover images", &["png", "jpg", "jpeg", "webp", "jxl"])
            .add_filter("PNG", &["png"])
            .add_filter("JPEG", &["jpg", "jpeg"])
            .add_filter("WebP", &["webp"])
            .add_filter("JPEG XL", &["jxl"])
            .set_title(format!("Choose {}", slot.label().to_lowercase()));
        if let Some(directory) = initial_directory {
            dialog = dialog.set_directory(directory);
        }
        if let Some(path) = dialog.pick_file() {
            self.start_load_art(slot, path, context);
        }
    }

    pub fn start_load_art(&mut self, slot: ArtSlot, path: PathBuf, context: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let context = context.clone();
        let thread_path = path.clone();
        std::thread::spawn(move || {
            let result = load_cover_image(&thread_path).map_err(|error| format!("{error:#}"));
            let _ = tx.send((slot, result));
            context.request_repaint();
        });
        self.art_rx = Some(rx);
        self.loading_art = Some(slot);
        self.pending_status = Some(format!("Reading {}…", path.display()));
        self.pending_logs.push(format!(
            "Loading {} {}",
            slot.label().to_lowercase(),
            path.display()
        ));
    }

    pub fn clear_art(&mut self, slot: ArtSlot) {
        // Invalidate an in-flight load for this slot so it cannot repopulate
        // the image after the user explicitly clears it. A load for the other
        // slot should continue.
        if self.loading_art == Some(slot) {
            self.art_rx = None;
            self.loading_art = None;
        }
        match slot {
            ArtSlot::Front => {
                self.artwork.front = None;
                self.front_texture = None;
            }
            ArtSlot::Back => {
                self.artwork.back = None;
                self.back_texture = None;
            }
        }
        self.pending_status = Some(format!("Cleared {}.", slot.label().to_lowercase()));
    }

    pub fn texture(&self, slot: ArtSlot) -> Option<&egui::TextureHandle> {
        match slot {
            ArtSlot::Front => self.front_texture.as_ref(),
            ArtSlot::Back => self.back_texture.as_ref(),
        }
    }

    pub fn image(&self, slot: ArtSlot) -> Option<&Arc<DecodedImage>> {
        match slot {
            ArtSlot::Front => self.artwork.front.as_ref(),
            ArtSlot::Back => self.artwork.back.as_ref(),
        }
    }

    pub fn suggested_export_name(
        &self,
        source: Option<&SourceInfo>,
        kind: CoverExportKind,
    ) -> String {
        let stem = source
            .and_then(|source| source.path.file_stem())
            .map(|stem| sanitized_base_name(&stem.to_string_lossy()))
            .unwrap_or_else(|| "cover".to_string());
        let suffix = match kind {
            CoverExportKind::TemplatePdf => "cover-template",
            CoverExportKind::PrintPdf => "cover-print",
            CoverExportKind::Png300 => "cover-300dpi",
        };
        format!("{stem}-{suffix}.{}", kind.extension())
    }

    pub fn start_export(
        &mut self,
        kind: CoverExportKind,
        path: PathBuf,
        source_path: Option<&Path>,
        context: &egui::Context,
    ) {
        if self.exporting {
            self.pending_status = Some("A cover export is already running.".to_string());
            return;
        }
        if source_path.is_some_and(|source| paths_conflict(source, &path)) {
            self.pending_error =
                Some("Choose a cover export name different from the source PDF.".to_string());
            return;
        }
        let geometry = match self.geometry() {
            Ok(geometry) => geometry,
            Err(error) => {
                self.pending_error = Some(error);
                return;
            }
        };
        let settings = self.settings.clone();
        let artwork = self.artwork.clone();
        let (tx, rx) = mpsc::channel();
        let context = context.clone();
        let output = path.clone();
        std::thread::spawn(move || {
            let result = match kind {
                CoverExportKind::TemplatePdf => export_template_pdf(&geometry, &settings, &output),
                CoverExportKind::PrintPdf => {
                    export_print_pdf(&geometry, &artwork, &settings, &output)
                }
                CoverExportKind::Png300 => export_print_png(&geometry, &artwork, &output),
            }
            .map_err(|error| format!("{error:#}"));
            let _ = tx.send(result);
            context.request_repaint();
        });
        self.export_rx = Some(rx);
        self.exporting = true;
        self.pending_status = Some(format!("Exporting {}…", kind.label()));
        self.pending_logs
            .push(format!("Exporting {} to {}", kind.label(), path.display()));
    }

    pub fn template_pages(&self) -> Option<usize> {
        let geometry = self.geometry().ok()?;
        template_page_count(&geometry, &self.settings).ok()
    }

    pub fn poll(&mut self, context: &egui::Context) {
        let art_result = self.art_rx.as_ref().map(Receiver::try_recv);
        match art_result {
            Some(Ok((slot, Ok(image)))) => {
                self.art_rx = None;
                self.loading_art = None;
                let (width, height, rgba) = image.preview();
                let texture = context.load_texture(
                    slot.texture_name(),
                    egui::ColorImage::from_rgba_unmultiplied(
                        [width as usize, height as usize],
                        rgba,
                    ),
                    egui::TextureOptions::LINEAR,
                );
                let display_name = image
                    .path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_else(|| slot.label().to_string());
                match slot {
                    ArtSlot::Front => {
                        self.artwork.front = Some(image);
                        self.front_texture = Some(texture);
                    }
                    ArtSlot::Back => {
                        self.artwork.back = Some(image);
                        self.back_texture = Some(texture);
                    }
                }
                self.pending_status = Some(format!("Loaded {} · {display_name}", slot.label()));
                self.pending_logs
                    .push(format!("Loaded {} · {display_name}", slot.label()));
            }
            Some(Ok((slot, Err(error)))) => {
                self.art_rx = None;
                self.loading_art = None;
                self.pending_status = Some(format!("Could not load {}.", slot.label()));
                self.pending_logs
                    .push(format!("{} load failed: {error}", slot.label()));
                self.pending_error = Some(error);
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.art_rx = None;
                self.loading_art = None;
                self.pending_error =
                    Some("The cover image loader stopped unexpectedly.".to_string());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let export_result = self.export_rx.as_ref().map(Receiver::try_recv);
        match export_result {
            Some(Ok(Ok(report))) => {
                self.export_rx = None;
                self.exporting = false;
                self.pending_status = Some(format!(
                    "Exported {} · {} page(s) · {:.1} KB",
                    report.path.display(),
                    report.pages,
                    report.bytes as f64 / 1024.0
                ));
                self.pending_logs.push(format!(
                    "Wrote {} ({} page(s), {} bytes)",
                    report.path.display(),
                    report.pages,
                    report.bytes
                ));
                self.last_export = Some(report);
            }
            Some(Ok(Err(error))) => {
                self.export_rx = None;
                self.exporting = false;
                self.pending_status = Some("Cover export failed.".to_string());
                self.pending_logs
                    .push(format!("Cover export failed: {error}"));
                self.pending_error = Some(error);
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.export_rx = None;
                self.exporting = false;
                self.pending_error =
                    Some("The cover export worker stopped unexpectedly.".to_string());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        if self.loading_art.is_none() {
            if let Some((slot, path)) = self.pending_artwork.pop() {
                self.start_load_art(slot, path, context);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::impose::{build_plan, BindingMode, DuplexFlip};

    fn test_source() -> SourceInfo {
        SourceInfo {
            path: PathBuf::from("book.pdf"),
            title: "Book".to_string(),
            pdf_version: "1.4".to_string(),
            pages: (1..=16)
                .map(|number| crate::pdf::SourcePage {
                    number,
                    width_pt: 400.0,
                    height_pt: 600.0,
                    rotation: 0,
                    user_unit: 1.0,
                })
                .collect(),
            fingerprint: None,
            bytes: None,
        }
    }

    #[test]
    fn sync_uses_pdf_trim_leaf_and_signature_counts() {
        let source = test_source();
        let plan = build_plan(BindingMode::Booklet, 4, 16, DuplexFlip::ShortEdge);
        let mut studio = CoverStudio::default();
        studio.sync_from_source(Some(&source), &plan);
        assert!(studio.source_synced);
        assert!((studio.settings.trim_width_mm - 400.0 / crate::layout::PT_PER_MM).abs() < 1e-9);
        assert!((studio.settings.trim_height_mm - 600.0 / crate::layout::PT_PER_MM).abs() < 1e-9);
        assert_eq!(studio.settings.sheet_count, 8);
        assert_eq!(studio.settings.signature_count, 1);
    }

    #[test]
    fn typeset_sync_updates_trim_metadata_and_millimetre_spine() {
        use crate::typeset::{layout, BookManuscript, TypesetSettings};
        let mut manuscript = BookManuscript::blank();
        manuscript.title = "Synced Book".to_string();
        manuscript.subtitle = "A Subtitle".to_string();
        manuscript.author = "A. Author".to_string();
        manuscript.front_matter.title = manuscript.title.clone();
        let document = layout::paginate(&manuscript, &TypesetSettings::default());
        let mut studio = CoverStudio::default();
        studio.sync_from_typeset(&document, &manuscript);
        assert!((studio.settings.trim_width_mm - document.trim_width_mm).abs() < 1e-9);
        assert_eq!(
            studio.settings.sheet_count,
            document.total_pages.div_ceil(2)
        );
        assert_eq!(studio.settings.signature_count, document.signature_count());
        assert_eq!(studio.artwork.front_title, "Synced Book");
        assert_eq!(studio.artwork.front_subtitle, "A Subtitle");
        assert_eq!(studio.artwork.front_author, "A. Author");
        let expected = f64::from(studio.settings.sheet_count) * studio.settings.caliper_mm()
            + studio.settings.swell_mm;
        assert!((studio.settings.spine_width_mm() - expected).abs() < 1e-9);
    }

    #[test]
    fn typeset_sync_updates_an_auto_spine_title_but_preserves_manual_text() {
        use crate::typeset::{layout, BookManuscript, TypesetSettings};
        let mut manuscript = BookManuscript::blank();
        manuscript.title = "Old Title".to_string();
        manuscript.front_matter.title = manuscript.title.clone();
        let mut studio = CoverStudio::default();
        let document = layout::paginate(&manuscript, &TypesetSettings::default());
        studio.sync_from_typeset(&document, &manuscript);
        assert_eq!(studio.artwork.spine_text.text, "Old Title");

        manuscript.title = "New Title".to_string();
        manuscript.front_matter.title = manuscript.title.clone();
        let document = layout::paginate(&manuscript, &TypesetSettings::default());
        studio.sync_from_typeset(&document, &manuscript);
        assert_eq!(studio.artwork.spine_text.text, "New Title");

        studio.artwork.spine_text.text = "Hand-set Spine".to_string();
        manuscript.title = "Third Title".to_string();
        manuscript.front_matter.title = manuscript.title.clone();
        let document = layout::paginate(&manuscript, &TypesetSettings::default());
        studio.sync_from_typeset(&document, &manuscript);
        assert_eq!(studio.artwork.spine_text.text, "Hand-set Spine");
    }

    #[test]
    fn swapping_trim_disables_pdf_sync() {
        let mut studio = CoverStudio::default();
        studio.settings.trim_width_mm = 123.0;
        studio.settings.trim_height_mm = 456.0;
        studio.settings.sync_from_pdf = true;
        studio.source_synced = true;
        studio.swap_trim();
        assert_eq!(studio.settings.trim_width_mm, 456.0);
        assert_eq!(studio.settings.trim_height_mm, 123.0);
        assert!(!studio.settings.sync_from_pdf);
        assert!(!studio.source_synced);
    }

    #[test]
    fn manual_mode_is_not_overwritten_by_sync() {
        let source = test_source();
        let plan = build_plan(BindingMode::Booklet, 4, 16, DuplexFlip::ShortEdge);
        let mut studio = CoverStudio::default();
        studio.settings.sync_from_pdf = false;
        studio.settings.trim_width_mm = 123.0;
        studio.settings.trim_height_mm = 456.0;
        studio.settings.sheet_count = 7;
        studio.sync_from_source(Some(&source), &plan);
        assert_eq!(studio.settings.trim_width_mm, 123.0);
        assert_eq!(studio.settings.trim_height_mm, 456.0);
        assert_eq!(studio.settings.sheet_count, 7);
        assert!(!studio.source_synced);
    }

    #[test]
    fn swapping_measured_trim_swaps_measured_dimensions() {
        let mut studio = CoverStudio::default();
        studio.settings.text_block_mode = crate::cover_calc::TextBlockMode::Measured;
        studio.settings.measured_width_mm = 152.0;
        studio.settings.measured_height_mm = 229.0;
        studio.settings.sync_from_pdf = true;
        studio.swap_trim();
        assert_eq!(studio.settings.measured_width_mm, 229.0);
        assert_eq!(studio.settings.measured_height_mm, 152.0);
        assert_eq!(studio.settings.trim_width_mm, 148.0);
        assert_eq!(studio.settings.trim_height_mm, 210.0);
        assert!(studio.settings.sync_from_pdf);
    }

    #[test]
    fn measured_mode_ignores_pdf_sync_dimensions() {
        let source = test_source();
        let plan = build_plan(BindingMode::Booklet, 4, 16, DuplexFlip::ShortEdge);
        let mut studio = CoverStudio::default();
        studio.settings.text_block_mode = crate::cover_calc::TextBlockMode::Measured;
        studio.settings.sync_from_pdf = true;
        studio.settings.measured_width_mm = 150.0;
        studio.settings.measured_height_mm = 230.0;
        studio.settings.measured_spine_mm = 20.0;
        studio.sync_from_source(Some(&source), &plan);
        assert_eq!(studio.settings.measured_width_mm, 150.0);
        assert_eq!(studio.settings.measured_height_mm, 230.0);
        assert_eq!(studio.settings.measured_spine_mm, 20.0);
        assert_eq!(studio.settings.trim_width_mm, 148.0);
        assert_eq!(studio.settings.trim_height_mm, 210.0);
        assert!(!studio.source_synced);
    }
}
