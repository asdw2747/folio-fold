//! Structured front matter, copyright page, dedication, and colophon layout
//! specifications. The paginator turns these specs into shaped pages so the
//! same content appears in the preview and the interior PDF.

use super::{BookManuscript, PageKind, TitlePageStyle, TypesetSettings};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrontAlign {
    #[default]
    Center,
    Left,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrontLayout {
    #[default]
    Flow,
    VerticalCenter,
    TitleLeft,
    TitleFramed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrontLine {
    pub text: String,
    pub size_pt: f64,
    pub bold: bool,
    pub italic: bool,
    pub align: FrontAlign,
    pub space_before_pt: f64,
    pub letter_spacing_em: f64,
}

impl FrontLine {
    pub fn new(text: impl Into<String>, size_pt: f64) -> Self {
        Self {
            text: text.into(),
            size_pt,
            bold: false,
            italic: false,
            align: FrontAlign::Center,
            space_before_pt: 0.0,
            letter_spacing_em: 0.0,
        }
    }

    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    pub fn left(mut self) -> Self {
        self.align = FrontAlign::Left;
        self
    }

    pub fn spaced(mut self) -> Self {
        self.letter_spacing_em = 0.06;
        self
    }

    pub fn after(mut self, points: f64) -> Self {
        self.space_before_pt = points;
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrontPageSpec {
    pub kind: PageKind,
    pub layout: FrontLayout,
    pub lines: Vec<FrontLine>,
}

impl FrontPageSpec {
    pub fn blank() -> Self {
        Self {
            kind: PageKind::Blank,
            layout: FrontLayout::Flow,
            lines: Vec::new(),
        }
    }
}

pub fn build_front_matter(
    manuscript: &BookManuscript,
    _settings: &TypesetSettings,
) -> Vec<FrontPageSpec> {
    let front = &manuscript.front_matter;
    let mut pages = Vec::new();

    if front.half_title {
        ensure_recto(&mut pages);
        let mut lines = vec![FrontLine::new(&front.title, 19.0).spaced()];
        if !front.subtitle.trim().is_empty() {
            lines.push(FrontLine::new(&front.subtitle, 10.5).italic().after(8.0));
        }
        pages.push(FrontPageSpec {
            kind: PageKind::HalfTitle,
            layout: FrontLayout::VerticalCenter,
            lines,
        });
        // A half-title always has a blank verso so the full title falls on a
        // recto without disturbing the rest of the front matter.
        pages.push(FrontPageSpec::blank());
    }

    if front.title_page {
        ensure_recto(&mut pages);
        let (layout, align) = match front.title_style {
            TitlePageStyle::ClassicCentered => (FrontLayout::VerticalCenter, FrontAlign::Center),
            TitlePageStyle::ModernLeft => (FrontLayout::TitleLeft, FrontAlign::Left),
            TitlePageStyle::FramedOrnament => (FrontLayout::TitleFramed, FrontAlign::Center),
        };
        let mut lines = Vec::new();
        if front.title_style == TitlePageStyle::FramedOrnament && !front.ornament.trim().is_empty()
        {
            lines.push(
                FrontLine::new(&front.ornament, 15.0)
                    .after(0.0)
                    .with_align(align),
            );
        }
        let title_size = match front.title.chars().count() {
            0..=28 => 28.0,
            29..=44 => 23.0,
            _ => 20.0,
        };
        lines.push(
            FrontLine::new(&front.title, title_size)
                .bold()
                .spaced()
                .with_align(align),
        );
        if !front.subtitle.trim().is_empty() {
            lines.push(
                FrontLine::new(&front.subtitle, 13.5)
                    .italic()
                    .after(12.0)
                    .with_align(align),
            );
        }
        if !front.author.trim().is_empty() {
            lines.push(
                FrontLine::new(&front.author, 12.5)
                    .after(28.0)
                    .with_align(align),
            );
        }
        if !front.source_credit.trim().is_empty() {
            lines.push(
                FrontLine::new(&front.source_credit, 8.5)
                    .after(10.0)
                    .with_align(align),
            );
        }
        if front.title_style != TitlePageStyle::FramedOrnament && !front.ornament.trim().is_empty()
        {
            lines.push(
                FrontLine::new(&front.ornament, 14.0)
                    .after(18.0)
                    .with_align(align),
            );
        }
        if !front.imprint.trim().is_empty() || !front.imprint_year.trim().is_empty() {
            let imprint = [front.imprint.trim(), front.imprint_year.trim()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
            lines.push(
                FrontLine::new(imprint, 9.0)
                    .spaced()
                    .after(26.0)
                    .with_align(align),
            );
        }
        pages.push(FrontPageSpec {
            kind: PageKind::Title,
            layout,
            lines,
        });
    }

    if front.copyright_page {
        ensure_verso(&mut pages);
        pages.push(copyright_page(manuscript));
    }

    if !front.dedication.trim().is_empty() {
        ensure_recto(&mut pages);
        pages.push(FrontPageSpec {
            kind: PageKind::Dedication,
            layout: FrontLayout::VerticalCenter,
            lines: vec![FrontLine::new(&front.dedication, 13.0).italic()],
        });
    }

    // The body must open on a recto. The chapter engine also enforces this for
    // recto chapter starts, but keeping the front matter even avoids a surprise
    // blank leaf in editions that use continuous or new-page chapters.
    ensure_recto(&mut pages);
    pages
}

fn copyright_page(manuscript: &BookManuscript) -> FrontPageSpec {
    let front = &manuscript.front_matter;
    let year = if front.imprint_year.trim().is_empty() {
        current_year().to_string()
    } else {
        front.imprint_year.trim().to_string()
    };
    let author = if !front.author.trim().is_empty() {
        front.author.trim()
    } else if !manuscript.author.trim().is_empty() {
        manuscript.author.trim()
    } else {
        "the author"
    };
    let mut lines = Vec::new();
    lines.push(FrontLine::new(format!("Copyright © {year} {author}"), 9.0).left());
    if !front.source_author.trim().is_empty() {
        lines.push(
            FrontLine::new(format!("Original work by {}", front.source_author), 8.5)
                .left()
                .after(8.0),
        );
    }
    if !front.source_url.trim().is_empty() {
        lines.push(
            FrontLine::new(format!("Source: {}", front.source_url), 8.5)
                .left()
                .after(3.0),
        );
    }
    if !front.edition_notice.trim().is_empty() {
        lines.push(
            FrontLine::new(&front.edition_notice, 8.5)
                .left()
                .after(12.0),
        );
    }
    if !front.typeset_by.trim().is_empty() {
        lines.push(FrontLine::new(&front.typeset_by, 8.5).left().after(8.0));
    }
    if !front.disclaimer.trim().is_empty() {
        lines.push(FrontLine::new(&front.disclaimer, 8.0).left().after(14.0));
    }
    FrontPageSpec {
        kind: PageKind::Copyright,
        layout: FrontLayout::Flow,
        lines,
    }
}

pub fn colophon_page(
    manuscript: &BookManuscript,
    settings: &TypesetSettings,
) -> Option<FrontPageSpec> {
    let spec = &manuscript.front_matter.colophon;
    if !spec.enabled {
        return None;
    }
    let mut lines = vec![
        FrontLine::new("COLOPHON", 13.0).bold().spaced(),
        FrontLine::new("", 5.0),
    ];
    let typeface = if spec.typeface.trim().is_empty() {
        settings.body_font.label()
    } else {
        spec.typeface.trim()
    };
    lines.push(
        FrontLine::new(format!("Set in {typeface}"), 9.5)
            .after(12.0)
            .italic(),
    );
    if !spec.paper_stock.trim().is_empty() {
        lines.push(FrontLine::new(&spec.paper_stock, 9.0).after(6.0));
    }
    if !spec.binding.trim().is_empty() {
        lines.push(FrontLine::new(&spec.binding, 9.0).after(6.0));
    }
    if !spec.completion_date.trim().is_empty() || !spec.location.trim().is_empty() {
        let place = [spec.completion_date.trim(), spec.location.trim()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        lines.push(FrontLine::new(place, 9.0).after(10.0));
    }
    if !spec.custom_text.trim().is_empty() {
        lines.push(FrontLine::new(&spec.custom_text, 9.0).after(10.0));
    }
    if !spec.software_credit.trim().is_empty() {
        lines.push(FrontLine::new(&spec.software_credit, 8.0).after(18.0));
    }
    if lines.len() <= 2 {
        return None;
    }
    Some(FrontPageSpec {
        kind: PageKind::Colophon,
        layout: FrontLayout::VerticalCenter,
        lines,
    })
}

impl FrontLine {
    fn with_align(mut self, align: FrontAlign) -> Self {
        self.align = align;
        self
    }
}

pub fn ensure_recto(pages: &mut Vec<FrontPageSpec>) {
    if pages.len() % 2 == 1 {
        pages.push(FrontPageSpec::blank());
    }
}

pub fn ensure_verso(pages: &mut Vec<FrontPageSpec>) {
    if pages.len().is_multiple_of(2) {
        pages.push(FrontPageSpec::blank());
    }
}

fn current_year() -> i32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() / 86_400)
        .unwrap_or(0) as i64;
    // Howard Hinnant's civil-from-days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = mp + if mp < 10 { 3 } else { -9 };
    (y + if month <= 2 { 1 } else { 0 }) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typeset::BookManuscript;

    #[test]
    fn front_matter_keeps_title_and_copyright_on_a_spread() {
        let manuscript = BookManuscript::blank();
        let settings = TypesetSettings::default();
        let pages = build_front_matter(&manuscript, &settings);
        assert_eq!(pages[0].kind, PageKind::Title);
        assert_eq!(pages[1].kind, PageKind::Copyright);
        assert_eq!(pages.len() % 2, 0);
    }

    #[test]
    fn half_title_forces_a_blank_verso() {
        let mut manuscript = BookManuscript::blank();
        manuscript.front_matter.half_title = true;
        let pages = build_front_matter(&manuscript, &TypesetSettings::default());
        assert_eq!(pages[0].kind, PageKind::HalfTitle);
        assert_eq!(pages[1].kind, PageKind::Blank);
        assert_eq!(pages[2].kind, PageKind::Title);
    }
}
