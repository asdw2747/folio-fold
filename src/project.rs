//! FolioFold project files.
//!
//! A `.folio` file is a self-contained JSON document containing the editable
//! manuscript, front matter, colophon, typeset settings, cover metadata, and
//! the last active workspace. Cover artwork paths are intentionally referenced
//! rather than copied; the typeset manuscript itself is always stored.

use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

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
pub struct ProjectCover {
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
        let directory = tempfile::tempdir().expect("temp dir");
        let path = directory.path().join("book.folio");
        save(&path, &project).expect("save");
        let loaded = load(&path).expect("load");
        assert_eq!(loaded.manuscript.title, "Round Trip");
        assert!(loaded.typeset.drop_cap);
        assert_eq!(loaded.cover.front_title, "Round Trip");
    }
}
