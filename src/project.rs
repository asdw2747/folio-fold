//! FolioFold project files.
//!
//! A `.folio` file is a self-contained JSON document containing the editable
//! manuscript, front matter, colophon, typeset settings, cover metadata, and
//! the last active workspace. Cover artwork paths are intentionally referenced
//! rather than copied; the typeset manuscript itself is always stored.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::app::Settings;
use crate::cover_calc::CoverSettings;
use crate::typeset::{BookManuscript, TypesetSettings};

pub const PROJECT_FORMAT_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProjectWorkspace {
    #[default]
    Typeset,
    Imposition,
    Cover,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProjectCover {
    /// Full cover configuration. Older project files that predate this field
    /// fall back to the individually persisted fields below.
    pub settings: Option<CoverSettings>,
    pub front_art: Option<PathBuf>,
    pub back_art: Option<PathBuf>,
    pub spine_title_padding_mm: f64,
    pub trim_width_mm: f64,
    pub trim_height_mm: f64,
    pub sheet_count: u32,
    pub signature_count: u32,
    pub spine_title: String,
    pub spine_title_size_mm: f64,
    pub spine_title_color: [u8; 3],
    pub spine_title_bottom_to_top: bool,
    pub spine_title_alignment: String,
    pub background: [u8; 3],
    pub front_title: String,
    pub front_subtitle: String,
    pub front_author: String,
    pub millimeter_spine: bool,
    pub swell_mm: f64,
    pub swell_percent: f64,
    pub sync_from_pdf: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FolioProject {
    pub format_version: u32,
    pub manuscript: BookManuscript,
    pub typeset: TypesetSettings,
    #[serde(default)]
    pub imposition: Option<Settings>,
    pub workspace: ProjectWorkspace,
    pub cover: ProjectCover,
    #[serde(default)]
    pub source_path: Option<std::path::PathBuf>,
    #[serde(default)]
    pub selected_chapter: usize,
}

impl FolioProject {
    pub fn new(manuscript: BookManuscript, typeset: TypesetSettings) -> Self {
        Self {
            format_version: PROJECT_FORMAT_VERSION,
            manuscript,
            typeset,
            imposition: None,
            workspace: ProjectWorkspace::Typeset,
            cover: ProjectCover::default(),
            source_path: None,
            selected_chapter: 0,
        }
    }
}

pub fn save(path: &Path, project: &FolioProject) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(project).context("Could not serialize project")?;
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(parent).with_context(|| {
        format!(
            "Could not create a temporary project in {}",
            parent.display()
        )
    })?;
    std::io::Write::write_all(&mut temporary, &bytes)?;
    temporary.as_file().sync_all()?;
    temporary
        .persist(path)
        .map_err(|error| error.error)
        .with_context(|| format!("Could not replace {}", path.display()))?;
    Ok(())
}

pub fn load(path: &Path) -> Result<FolioProject> {
    let bytes = std::fs::read(path)
        .with_context(|| format!("Could not read project {}", path.display()))?;
    let project: FolioProject = serde_json::from_slice(&bytes)
        .with_context(|| format!("{} is not a valid FolioFold project.", path.display()))?;
    if project.format_version > PROJECT_FORMAT_VERSION {
        bail!(
            "{} was written by a newer FolioFold version (format {}).",
            path.display(),
            project.format_version
        );
    }
    Ok(project)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cover_calc::{BoardPreset, CoverSettings, CoverStyle, TemplateSheet, TextPaper};

    #[test]
    fn project_round_trip_keeps_manuscript_and_settings() {
        let mut manuscript = BookManuscript::blank();
        manuscript.title = "Round Trip".to_string();
        manuscript.front_matter.dedication = "For the bindery".to_string();
        let settings = TypesetSettings {
            drop_cap: true,
            ..TypesetSettings::default()
        };
        let mut project = FolioProject::new(manuscript, settings);
        project.cover.front_title = "Round Trip".to_string();
        project.cover.settings = Some(CoverSettings {
            style: CoverStyle::Hardcover,
            paper: TextPaper::Bond24,
            board: BoardPreset::Pt80,
            template_sheet: TemplateSheet::LetterPortrait,
            print_sheet: crate::cover_calc::PrintSheet::LegalPortrait,
            include_trim_marks: false,
            ..CoverSettings::default()
        });
        project.cover.front_art = Some(PathBuf::from("front.png"));
        project.cover.back_art = Some(PathBuf::from("back.png"));
        project.cover.spine_title_padding_mm = 3.25;
        project.imposition = Some(crate::app::Settings::default());
        let directory = tempfile::tempdir().expect("temp dir");
        let path = directory.path().join("book.folio");
        save(&path, &project).expect("save");
        let loaded = load(&path).expect("load");
        assert_eq!(loaded.manuscript.title, "Round Trip");
        assert!(loaded.typeset.drop_cap);
        assert_eq!(loaded.cover.front_title, "Round Trip");
        let cover = loaded.cover.settings.expect("cover settings");
        assert_eq!(cover.style, CoverStyle::Hardcover);
        assert_eq!(cover.paper, TextPaper::Bond24);
        assert_eq!(cover.board, BoardPreset::Pt80);
        assert_eq!(cover.template_sheet, TemplateSheet::LetterPortrait);
        assert_eq!(
            cover.print_sheet,
            crate::cover_calc::PrintSheet::LegalPortrait
        );
        assert!(!cover.include_trim_marks);
        assert_eq!(loaded.cover.front_art, Some(PathBuf::from("front.png")));
        assert_eq!(loaded.cover.back_art, Some(PathBuf::from("back.png")));
        assert!((loaded.cover.spine_title_padding_mm - 3.25).abs() < 1e-9);
        assert!(loaded.imposition.is_some());
    }

    #[test]
    fn older_project_files_default_measured_mode_fields() {
        let mut project = FolioProject::new(
            BookManuscript::blank(),
            crate::typeset::TypesetSettings::default(),
        );
        project.cover.settings = Some(CoverSettings::default());
        let mut value = serde_json::to_value(&project).expect("serialize project");
        let settings = value
            .get_mut("cover")
            .and_then(|cover| cover.get_mut("settings"))
            .and_then(|settings| settings.as_object_mut())
            .expect("cover settings object");
        for key in [
            "text_block_mode",
            "measured_width_mm",
            "measured_height_mm",
            "measured_spine_mm",
            "fore_edge_allowance_mm",
            "spine_wrap_allowance_mm",
        ] {
            settings.remove(key);
        }
        let directory = tempfile::tempdir().expect("temp dir");
        let path = directory.path().join("legacy.folio");
        std::fs::write(
            &path,
            serde_json::to_vec_pretty(&value).expect("serialize legacy json"),
        )
        .expect("write legacy project");
        let loaded = load(&path).expect("load legacy project");
        let cover = loaded.cover.settings.expect("cover settings");
        assert_eq!(
            cover.text_block_mode,
            crate::cover_calc::TextBlockMode::Calculated
        );
        assert!(!cover.is_measured_block());
        assert!((cover.measured_width_mm - 148.0).abs() < 1e-9);
        assert!((cover.measured_height_mm - 210.0).abs() < 1e-9);
        assert!((cover.measured_spine_mm - 13.8).abs() < 1e-9);
        assert!((cover.fore_edge_allowance_mm - 1.5).abs() < 1e-9);
        assert!((cover.spine_wrap_allowance_mm - 0.4).abs() < 1e-9);
    }

    #[test]
    fn project_round_trip_keeps_measured_block_and_legal_sheet_presets() {
        let mut project = FolioProject::new(
            BookManuscript::blank(),
            crate::typeset::TypesetSettings::default(),
        );
        project.cover.settings = Some(CoverSettings {
            style: CoverStyle::Hardcover,
            text_block_mode: crate::cover_calc::TextBlockMode::Measured,
            measured_width_mm: 152.4,
            measured_height_mm: 228.6,
            measured_spine_mm: 18.25,
            fore_edge_allowance_mm: 2.25,
            spine_wrap_allowance_mm: 0.8,
            template_sheet: TemplateSheet::LegalLandscape,
            print_sheet: crate::cover_calc::PrintSheet::LegalLandscape,
            ..CoverSettings::default()
        });
        let directory = tempfile::tempdir().expect("temp dir");
        let path = directory.path().join("measured.folio");
        save(&path, &project).expect("save");
        let loaded = load(&path).expect("load");
        let cover = loaded.cover.settings.expect("cover settings");
        assert_eq!(
            cover.text_block_mode,
            crate::cover_calc::TextBlockMode::Measured
        );
        assert!((cover.measured_width_mm - 152.4).abs() < 1e-9);
        assert!((cover.measured_height_mm - 228.6).abs() < 1e-9);
        assert!((cover.measured_spine_mm - 18.25).abs() < 1e-9);
        assert!((cover.fore_edge_allowance_mm - 2.25).abs() < 1e-9);
        assert!((cover.spine_wrap_allowance_mm - 0.8).abs() < 1e-9);
        assert_eq!(cover.template_sheet, TemplateSheet::LegalLandscape);
        assert_eq!(
            cover.print_sheet,
            crate::cover_calc::PrintSheet::LegalLandscape
        );
    }
}
