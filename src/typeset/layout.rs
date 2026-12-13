//! Shaping, line breaking, pagination, and page assembly.
//!
//! The layout pass is deliberately independent of egui. It produces a
//! [`TypesetDocument`] containing shaped glyphs, which both the spread preview
//! and the PDF writer consume. The two representations therefore share the
//! same line breaks, margins, folios, and page order.

use std::sync::OnceLock;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, Weight, Wrap};
use hyphenation::{Hyphenator, Language, Load, Standard};
use unicode_segmentation::UnicodeSegmentation;

use super::fonts::{self, FaceId};
use super::front_matter::{
    build_front_matter, colophon_page, FrontAlign, FrontLayout, FrontPageSpec,
};
use super::{
    Block, BookManuscript, DropCap, InlineRun, PageKind, TypesetDocument, TypesetGlyph,
    TypesetLine, TypesetPage, TypesetRule, TypesetRun, TypesetSettings,
};

const BODY_INK: [u8; 3] = [30, 31, 34];
const MARK_INK: [u8; 3] = [78, 82, 88];

fn hyphenator() -> &'static Standard {
    static HYPHENATOR: OnceLock<Standard> = OnceLock::new();
    HYPHENATOR.get_or_init(|| {
        Standard::from_embedded(Language::EnglishUS).expect("embedded en-us dictionary")
    })
}

pub fn paginate(manuscript: &BookManuscript, settings: &TypesetSettings) -> TypesetDocument {
    let mut engine = TextEngine::new(manuscript, settings);
    let mut pages: Vec<TypesetPage> = Vec::new();

    for spec in build_front_matter(manuscript, settings) {
        let physical_index = pages.len() as u32 + 1;
        pages.push(engine.render_front_page(&spec, physical_index, settings));
    }

    let mut current: Option<PageBuilder> = None;

    for (chapter_index, chapter) in manuscript.chapters.iter().enumerate() {
        if chapter.blocks.is_empty() {
            continue;
        }
        let chapter_title = if chapter.title.trim().is_empty() {
            format!("Chapter {}", chapter_index + 1)
        } else {
            chapter.title.clone()
        };

        let start_new = match settings.chapter_start {
            super::ChapterStart::Continuous => current
                .as_ref()
                .is_none_or(|page| page.remaining_lines() < 3),
            super::ChapterStart::NewPage | super::ChapterStart::Recto => true,
        };
        if start_new {
            if let Some(builder) = current.take() {
                engine.finish_page(&mut pages, builder, manuscript, settings);
            }
            if settings.chapter_start == super::ChapterStart::Recto && pages.len() % 2 == 1 {
                let physical_index = pages.len() as u32 + 1;
                pages.push(engine.blank_page(physical_index, settings));
            }
            let physical_index = pages.len() as u32 + 1;
            current = Some(engine.begin_body_page(
                physical_index,
                settings,
                PageKind::ChapterStart,
                Some(chapter_index),
                &chapter_title,
            ));
        }

        if let Some(builder) = current.as_mut() {
            engine.add_chapter_opening(builder, &chapter_title, settings);
            let mut previous_was_scene_break = false;
            let mut first_paragraph = true;
            for block in &chapter.blocks {
                match block {
                    Block::Paragraph(runs) => {
                        let mut first_indent = if first_paragraph || previous_was_scene_break {
                            0.0
                        } else {
                            settings.first_line_indent_em * settings.font_size_pt
                        };
                        let start = 0;
                        if first_paragraph && settings.drop_cap {
                            if let Some((cap, offset, cap_indent)) = prepare_drop_cap(
                                runs,
                                settings,
                                builder.cursor_y,
                                builder.text_left,
                            ) {
                                builder.page.drop_cap = Some(cap);
                                engine.flow_paragraph(
                                    builder,
                                    &mut pages,
                                    manuscript,
                                    settings,
                                    runs,
                                    ParagraphOptions {
                                        size_pt: settings.font_size_pt,
                                        first_indent_pt: 0.0,
                                        drop_cap_indent_pt: cap_indent,
                                        drop_cap_lines: settings.drop_cap_lines.clamp(2, 3),
                                        left_indent_pt: 0.0,
                                        start: offset,
                                        justify: settings.justify,
                                        color: BODY_INK,
                                    },
                                );
                                first_indent = 0.0;
                                first_paragraph = false;
                                previous_was_scene_break = false;
                                // The drop cap was already rendered by the
                                // paragraph call above.
                                let _ = first_indent;
                                continue;
                            }
                        }
                        engine.flow_paragraph(
                            builder,
                            &mut pages,
                            manuscript,
                            settings,
                            runs,
                            ParagraphOptions {
                                size_pt: settings.font_size_pt,
                                first_indent_pt: first_indent,
                                drop_cap_indent_pt: 0.0,
                                drop_cap_lines: 0,
                                left_indent_pt: 0.0,
                                start,
                                justify: settings.justify,
                                color: BODY_INK,
                            },
                        );
                        first_paragraph = false;
                        previous_was_scene_break = false;
                    }
                    Block::Heading { level, runs } => {
                        let size = match level {
                            1 => settings.font_size_pt * 1.55,
                            2 => settings.font_size_pt * 1.3,
                            _ => settings.font_size_pt * 1.08,
                        };
                        engine.add_heading(
                            builder, &mut pages, manuscript, settings, runs, size, true, 8.0, 5.0,
                        );
                        previous_was_scene_break = false;
                    }
                    Block::BlockQuote(runs) => {
                        let italic_runs: Vec<InlineRun> = runs
                            .iter()
                            .map(|run| InlineRun {
                                text: run.text.clone(),
                                italic: true,
                                bold: run.bold,
                            })
                            .collect();
                        engine.flow_paragraph(
                            builder,
                            &mut pages,
                            manuscript,
                            settings,
                            &italic_runs,
                            ParagraphOptions {
                                size_pt: settings.font_size_pt * 0.97,
                                first_indent_pt: 0.0,
                                drop_cap_indent_pt: 0.0,
                                drop_cap_lines: 0,
                                left_indent_pt: 18.0,
                                start: 0,
                                justify: settings.justify,
                                color: [62, 65, 70],
                            },
                        );
                        previous_was_scene_break = false;
                    }
                    Block::SceneBreak | Block::HorizontalRule => {
                        engine.add_scene_break(builder, &mut pages, manuscript, settings);
                        previous_was_scene_break = true;
                        first_paragraph = false;
                    }
                }
            }
        }
    }

    if let Some(builder) = current.take() {
        engine.finish_page(&mut pages, builder, manuscript, settings);
    }

    if let Some(colophon) = colophon_page(manuscript, settings) {
        if pages.len() % 2 == 1 {
            pages.push(engine.blank_page(pages.len() as u32 + 1, settings));
        }
        let physical_index = pages.len() as u32 + 1;
        pages.push(engine.render_front_page(&colophon, physical_index, settings));
    }

    if pages.is_empty() {
        pages.push(engine.blank_page(1, settings));
    }

    let signature_pages = settings.signature_sheets.saturating_mul(4).max(4);
    if settings.signature_padding {
        let target = pages.len().div_ceil(signature_pages as usize) * signature_pages as usize;
        while pages.len() < target {
            pages.push(engine.blank_page(pages.len() as u32 + 1, settings));
        }
    }

    for page in &mut pages {
        page.signature = page.physical_index.saturating_sub(1) / signature_pages + 1;
    }

    let mut warnings = engine.warnings.clone();
    if settings.text_height_pt() < settings.line_height_pt() * 2.0 {
        warnings.push(
            "The margins leave less than two lines of text per page; pagination is forced and output may be clipped."
                .to_string(),
        );
    }
    if manuscript
        .chapters
        .iter()
        .all(|chapter| chapter.blocks.is_empty())
    {
        warnings.push(
            "No chapter text was found; the interior contains front matter only.".to_string(),
        );
    }
    if pages.len() > 2000 {
        warnings.push(format!(
            "This interior is {} pages. Signature padding and PDF export may take a moment.",
            pages.len()
        ));
    }

    let (trim_width_mm, trim_height_mm) = settings.trim_size_mm();
    TypesetDocument {
        total_pages: pages.len() as u32,
        pages,
        trim_width_mm,
        trim_height_mm,
        title: manuscript.title.clone(),
        subtitle: manuscript.subtitle.clone(),
        author: manuscript.author.clone(),
        signature_pages,
        warnings,
    }
}

fn prepare_drop_cap(
    runs: &[InlineRun],
    settings: &TypesetSettings,
    top_pt: f64,
    x_pt: f64,
) -> Option<(DropCap, usize, f64)> {
    let text: String = runs.iter().map(|run| run.text.as_str()).collect();
    let (index, character) = text
        .char_indices()
        .find(|(_, character)| !character.is_whitespace())?;
    if !character.is_alphabetic() {
        return None;
    }
    let lines = settings.drop_cap_lines.clamp(2, 3);
    let size = settings.font_size_pt * f64::from(lines) * 0.92;
    let face = FaceId::for_family(settings.body_font, false, false);
    let glyph = fonts::glyph_id(face, character).unwrap_or(0);
    let width = fonts::advance_pt(face, glyph, size) + size * 0.12;
    let offset = index + character.len_utf8();
    Some((
        DropCap {
            text: character.to_string(),
            face,
            x_pt,
            top_pt,
            size_pt: size,
            lines,
        },
        offset,
        width,
    ))
}

struct TextEngine<'a> {
    fonts: FontSystem,
    manuscript: &'a BookManuscript,
    settings: &'a TypesetSettings,
    warnings: Vec<String>,
}

impl<'a> TextEngine<'a> {
    fn new(manuscript: &'a BookManuscript, settings: &'a TypesetSettings) -> Self {
        Self {
            fonts: fonts::font_system(),
            manuscript,
            settings,
            warnings: Vec::new(),
        }
    }

    fn body_face(&self, bold: bool, italic: bool) -> FaceId {
        FaceId::for_family(self.settings.body_font, bold, italic)
    }

    fn body_line_height(&self) -> f64 {
        self.settings.line_height_pt()
    }

    fn begin_body_page(
        &mut self,
        physical_index: u32,
        settings: &TypesetSettings,
        kind: PageKind,
        chapter_index: Option<usize>,
        chapter_title: &str,
    ) -> PageBuilder {
        let recto = physical_index % 2 == 1;
        let (width_pt, height_pt) = settings.trim_size_pt();
        let (inside, outside) = (
            settings.margin_inside_mm * crate::layout::PT_PER_MM,
            settings.margin_outside_mm * crate::layout::PT_PER_MM,
        );
        let (left, right) = if recto {
            (inside, outside)
        } else {
            (outside, inside)
        };
        let top = settings.margin_top_mm * crate::layout::PT_PER_MM;
        let bottom = settings.margin_bottom_mm * crate::layout::PT_PER_MM;
        let header = header_template(settings, recto);
        let header = resolve_header(
            header,
            &self.manuscript.title,
            &self.manuscript.author,
            chapter_title,
            physical_index,
        );
        let page = TypesetPage {
            physical_index,
            folio: Some(physical_index),
            recto,
            kind,
            chapter_index,
            chapter_title: chapter_title.to_string(),
            header,
            signature: 0,
            width_pt,
            height_pt,
            lines: Vec::new(),
            ornaments: Vec::new(),
            rules: Vec::new(),
            drop_cap: None,
        };
        PageBuilder {
            page,
            text_left: left,
            text_width: (width_pt - left - right).max(20.0),
            text_top: top,
            text_bottom: (height_pt - bottom).max(top + 20.0),
            cursor_y: top,
            line_height: self.body_line_height(),
            suppress_header: kind == PageKind::ChapterStart,
            show_folio: true,
            column_indent: 0.0,
        }
    }

    fn blank_page(&self, physical_index: u32, settings: &TypesetSettings) -> TypesetPage {
        let recto = physical_index % 2 == 1;
        let (width_pt, height_pt) = settings.trim_size_pt();
        TypesetPage {
            physical_index,
            folio: None,
            recto,
            kind: PageKind::Blank,
            chapter_index: None,
            chapter_title: String::new(),
            header: String::new(),
            signature: 0,
            width_pt,
            height_pt,
            lines: Vec::new(),
            ornaments: Vec::new(),
            rules: Vec::new(),
            drop_cap: None,
        }
    }

    fn finish_page(
        &mut self,
        pages: &mut Vec<TypesetPage>,
        mut builder: PageBuilder,
        manuscript: &BookManuscript,
        settings: &TypesetSettings,
    ) {
        if builder.page.lines.is_empty()
            && builder.page.ornaments.is_empty()
            && builder.page.rules.is_empty()
            && builder.page.drop_cap.is_none()
            && builder.page.kind != PageKind::Blank
        {
            return;
        }
        if builder.page.kind != PageKind::Blank {
            if builder.show_folio {
                if let Some(folio) = builder.page.folio {
                    if let Some(line) = self.make_mark_line(
                        &folio.to_string(),
                        settings.font_size_pt * 0.72,
                        builder.page.width_pt,
                        builder.page.height_pt
                            - settings.margin_bottom_mm * crate::layout::PT_PER_MM * 0.43,
                        MARK_INK,
                    ) {
                        builder.page.lines.push(line);
                    }
                }
            }
            if !builder.suppress_header && !builder.page.header.trim().is_empty() {
                if let Some(line) = self.make_mark_line(
                    &builder.page.header,
                    settings.font_size_pt * 0.68,
                    builder.page.width_pt,
                    settings.margin_top_mm * crate::layout::PT_PER_MM * 0.47,
                    MARK_INK,
                ) {
                    builder.page.lines.push(line);
                }
            }
            builder.page.header = resolve_header(
                &builder.page.header,
                &manuscript.title,
                &manuscript.author,
                &builder.page.chapter_title,
                builder.page.physical_index,
            );
        }
        pages.push(builder.page);
    }

    fn make_mark_line(
        &mut self,
        text: &str,
        size_pt: f64,
        page_width: f64,
        baseline: f64,
        color: [u8; 3],
    ) -> Option<TypesetLine> {
        let face = self.body_face(false, false);
        let runs = vec![InlineRun::plain(text)];
        let shaped = self.shape_runs(&runs, size_pt, 0.0, face);
        if shaped.glyphs.is_empty() {
            return None;
        }
        let lines = self.break_lines(
            &shaped,
            0,
            (page_width - 36.0).max(40.0),
            0.0,
            0.0,
            0,
            false,
            false,
            size_pt * 1.35,
            baseline,
            18.0,
            0,
            color,
        );
        lines.into_iter().next().map(|mut broken| {
            let dx = (page_width - broken.line.width_pt) * 0.5 - broken.line.x_pt;
            shift_line_x(&mut broken.line, dx);
            broken.line
        })
    }

    fn render_front_page(
        &mut self,
        spec: &FrontPageSpec,
        physical_index: u32,
        settings: &TypesetSettings,
    ) -> TypesetPage {
        let recto = physical_index % 2 == 1;
        let (width_pt, height_pt) = settings.trim_size_pt();
        let (inside, outside) = (
            settings.margin_inside_mm * crate::layout::PT_PER_MM,
            settings.margin_outside_mm * crate::layout::PT_PER_MM,
        );
        let (left, right) = if recto {
            (inside, outside)
        } else {
            (outside, inside)
        };
        let top = settings.margin_top_mm * crate::layout::PT_PER_MM;
        let bottom = settings.margin_bottom_mm * crate::layout::PT_PER_MM;
        let mut page = TypesetPage {
            physical_index,
            folio: None,
            recto,
            kind: spec.kind,
            chapter_index: None,
            chapter_title: String::new(),
            header: String::new(),
            signature: 0,
            width_pt,
            height_pt,
            lines: Vec::new(),
            ornaments: Vec::new(),
            rules: Vec::new(),
            drop_cap: None,
        };
        if spec.kind == PageKind::Blank {
            return page;
        }
        let available_width = (width_pt - left - right).max(40.0);
        let content_width = match spec.layout {
            FrontLayout::TitleFramed => (available_width - 64.0).max(80.0),
            FrontLayout::Flow => (available_width - 36.0).max(80.0),
            _ => (available_width * 0.96).max(80.0),
        };
        let content_left = left + (available_width - content_width) * 0.5;
        let mut groups: Vec<(f64, FrontAlign, f64, Vec<TypesetLine>)> = Vec::new();
        let mut total_height = 0.0;
        for line in &spec.lines {
            let line_height = line.size_pt * 1.32;
            total_height += line.space_before_pt;
            if line.text.trim().is_empty() {
                total_height += line_height;
                groups.push((line.space_before_pt, line.align, line_height, Vec::new()));
                continue;
            }
            let face = self.body_face(line.bold, line.italic);
            let runs = vec![InlineRun {
                text: line.text.clone(),
                italic: line.italic,
                bold: line.bold,
            }];
            let shaped = self.shape_runs(&runs, line.size_pt, line.letter_spacing_em, face);
            let broken = self.break_lines(
                &shaped,
                0,
                content_width,
                0.0,
                0.0,
                0,
                false,
                false,
                line_height,
                0.0,
                0.0,
                0,
                BODY_INK,
            );
            total_height += broken.len() as f64 * line_height;
            groups.push((
                line.space_before_pt,
                line.align,
                line_height,
                broken.into_iter().map(|line| line.line).collect(),
            ));
        }

        let text_height = (height_pt - top - bottom).max(40.0);
        let mut cursor = match spec.layout {
            FrontLayout::VerticalCenter | FrontLayout::TitleFramed => {
                top + ((text_height - total_height) * 0.5).max(0.0)
            }
            FrontLayout::TitleLeft => top + text_height * 0.13,
            FrontLayout::Flow => top + 24.0,
        };
        let mut min_y: Option<f64> = None;
        let mut max_y: Option<f64> = None;
        for (space_before, align, group_line_height, lines) in groups {
            cursor += space_before;
            if lines.is_empty() {
                cursor += group_line_height;
                continue;
            }
            for mut line in lines {
                let desired_x = if align == FrontAlign::Center {
                    content_left + (content_width - line.width_pt) * 0.5
                } else {
                    content_left
                };
                let baseline = cursor + group_line_height * 0.72;
                shift_line(&mut line, desired_x, baseline);
                min_y =
                    Some(min_y.map_or(line.baseline_pt, |value: f64| value.min(line.baseline_pt)));
                max_y =
                    Some(max_y.map_or(line.baseline_pt, |value: f64| value.max(line.baseline_pt)));
                cursor += group_line_height;
                page.lines.push(line);
            }
        }
        if spec.layout == FrontLayout::Flow && page.lines.is_empty() {
            return page;
        }
        if spec.layout == FrontLayout::TitleFramed {
            if let (Some(min), Some(max)) = (min_y, max_y) {
                let inset = 22.0;
                let x0 = content_left - inset;
                let x1 = content_left + content_width + inset;
                let y0 = min - spec.lines.first().map_or(12.0, |line| line.size_pt) - inset;
                let y1 = max + 18.0 + inset;
                page.rules.push(TypesetRule {
                    x1_pt: x0,
                    y1_pt: y0,
                    x2_pt: x1,
                    y2_pt: y0,
                    width_pt: 0.8,
                    color: MARK_INK,
                });
                page.rules.push(TypesetRule {
                    x1_pt: x0,
                    y1_pt: y1,
                    x2_pt: x1,
                    y2_pt: y1,
                    width_pt: 0.8,
                    color: MARK_INK,
                });
                page.rules.push(TypesetRule {
                    x1_pt: x0,
                    y1_pt: y0,
                    x2_pt: x0,
                    y2_pt: y1,
                    width_pt: 0.8,
                    color: MARK_INK,
                });
                page.rules.push(TypesetRule {
                    x1_pt: x1,
                    y1_pt: y0,
                    x2_pt: x1,
                    y2_pt: y1,
                    width_pt: 0.8,
                    color: MARK_INK,
                });
            }
        }
        page
    }

    fn add_chapter_opening(
        &mut self,
        builder: &mut PageBuilder,
        title: &str,
        settings: &TypesetSettings,
    ) {
        if !builder.page.lines.is_empty() {
            builder.cursor_y += settings.font_size_pt * 1.2;
        }
        let size = settings.font_size_pt * 1.85;
        let face = self.body_face(true, false);
        let runs = vec![InlineRun {
            text: title.to_string(),
            italic: false,
            bold: true,
        }];
        self.add_centered_runs(builder, &runs, size, size * 1.25, face, 0.0, 10.0);
        if !settings.scene_break.trim().is_empty() {
            let ornament = vec![InlineRun::plain(settings.scene_break.clone())];
            self.add_centered_runs(
                builder,
                &ornament,
                settings.font_size_pt * 0.92,
                settings.font_size_pt * 1.5,
                self.body_face(false, false),
                0.0,
                6.0,
            );
        }
        builder.suppress_header = true;
        builder.page.kind = PageKind::ChapterStart;
    }

    #[allow(clippy::too_many_arguments)]
    fn add_centered_runs(
        &mut self,
        builder: &mut PageBuilder,
        runs: &[InlineRun],
        size_pt: f64,
        line_height: f64,
        face: FaceId,
        gap_before: f64,
        gap_after: f64,
    ) {
        if builder.remaining_height() < line_height + gap_before {
            return;
        }
        let shaped = self.shape_runs(runs, size_pt, 0.0, face);
        builder.cursor_y += gap_before;
        let broken = self.break_lines(
            &shaped,
            0,
            builder.text_width,
            0.0,
            0.0,
            0,
            false,
            false,
            line_height,
            builder.cursor_y + size_pt * 0.78,
            builder.text_left,
            0,
            BODY_INK,
        );
        for mut line in broken.into_iter().map(|line| line.line) {
            let dx = (builder.text_width - line.width_pt).max(0.0) * 0.5;
            shift_line_x(&mut line, dx);
            builder.add_line(line);
        }
        builder.cursor_y += gap_after;
    }

    #[allow(clippy::too_many_arguments)]
    fn add_heading(
        &mut self,
        builder: &mut PageBuilder,
        pages: &mut Vec<TypesetPage>,
        manuscript: &BookManuscript,
        settings: &TypesetSettings,
        runs: &[InlineRun],
        size_pt: f64,
        bold: bool,
        gap_before: f64,
        gap_after: f64,
    ) {
        if builder.remaining_lines() < 2 {
            if let Some(existing) = builder.take_for_break() {
                self.finish_page(pages, existing, manuscript, settings);
            }
            let physical_index = pages.len() as u32 + 1;
            *builder = self.begin_body_page(
                physical_index,
                settings,
                PageKind::Body,
                builder.page.chapter_index,
                &builder.page.chapter_title,
            );
        }
        let face = self.body_face(bold, false);
        let shaped = self.shape_runs(runs, size_pt, 0.0, face);
        let width = (builder.text_width - 36.0).max(40.0);
        builder.cursor_y += gap_before;
        let broken = self.break_lines(
            &shaped,
            0,
            width,
            0.0,
            0.0,
            0,
            false,
            false,
            size_pt * 1.35,
            builder.cursor_y + size_pt * 0.78,
            builder.text_left,
            0,
            BODY_INK,
        );
        for mut line in broken.into_iter().map(|line| line.line) {
            let dx = (builder.text_width - width).max(0.0) * 0.5;
            shift_line_x(&mut line, dx);
            builder.add_line(line);
        }
        builder.cursor_y += gap_after;
    }

    fn add_scene_break(
        &mut self,
        builder: &mut PageBuilder,
        pages: &mut Vec<TypesetPage>,
        manuscript: &BookManuscript,
        settings: &TypesetSettings,
    ) {
        let ornament = if settings.scene_break.trim().is_empty() {
            "* * *".to_string()
        } else {
            settings.scene_break.clone()
        };
        if builder.remaining_lines() < 2 {
            if let Some(existing) = builder.take_for_break() {
                self.finish_page(pages, existing, manuscript, settings);
            }
            let physical_index = pages.len() as u32 + 1;
            *builder = self.begin_body_page(
                physical_index,
                settings,
                PageKind::Body,
                builder.page.chapter_index,
                &builder.page.chapter_title,
            );
        }
        builder.cursor_y += settings.font_size_pt * 0.7;
        self.add_centered_runs(
            builder,
            &[InlineRun::plain(ornament)],
            settings.font_size_pt * 0.9,
            settings.font_size_pt * 1.5,
            self.body_face(false, false),
            0.0,
            settings.font_size_pt * 0.8,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn flow_paragraph(
        &mut self,
        builder: &mut PageBuilder,
        pages: &mut Vec<TypesetPage>,
        manuscript: &BookManuscript,
        settings: &TypesetSettings,
        runs: &[InlineRun],
        options: ParagraphOptions,
    ) {
        let face = self.body_face(false, false);
        let shaped = self.shape_runs(runs, options.size_pt, 0.0, face);
        if shaped.text.is_empty() {
            return;
        }
        let mut start = options.start.min(shaped.text.len());
        let mut first_line = true;
        let mut cap_lines_remaining = options.drop_cap_lines;
        while start < shaped.text.len() {
            if builder.remaining_lines() == 0 {
                if let Some(existing) = builder.take_for_break() {
                    self.finish_page(pages, existing, manuscript, settings);
                }
                let physical_index = pages.len() as u32 + 1;
                *builder = self.begin_body_page(
                    physical_index,
                    settings,
                    PageKind::Body,
                    builder.page.chapter_index,
                    &builder.page.chapter_title,
                );
            }
            let first_indent = if first_line {
                options.first_indent_pt
            } else {
                0.0
            };
            let cap_indent = if cap_lines_remaining > 0 {
                options.drop_cap_indent_pt
            } else {
                0.0
            };
            let lines = self.break_lines(
                &shaped,
                start,
                (builder.text_width - options.left_indent_pt).max(40.0),
                first_indent,
                cap_indent,
                cap_lines_remaining,
                options.justify,
                settings.hyphenate,
                builder.line_height,
                builder.cursor_y + options.size_pt * 0.78,
                builder.text_left + builder.column_indent + options.left_indent_pt,
                builder.page.physical_index as u64 * 1000 + builder.page.lines.len() as u64,
                options.color,
            );
            let line_count = lines.len();
            if line_count == 0 {
                break;
            }
            let capacity = builder.remaining_lines();
            if line_count <= capacity {
                for broken in lines {
                    builder.add_line(broken.line);
                }
                break;
            }
            let mut take = capacity.max(1);
            if line_count - take == 1 && take >= 2 && (take > 2 || first_line) {
                take -= 1;
            }
            if take == 1 && line_count > 2 && !first_line && capacity > 1 {
                if let Some(existing) = builder.take_for_break() {
                    self.finish_page(pages, existing, manuscript, settings);
                }
                let physical_index = pages.len() as u32 + 1;
                *builder = self.begin_body_page(
                    physical_index,
                    settings,
                    PageKind::Body,
                    builder.page.chapter_index,
                    &builder.page.chapter_title,
                );
                continue;
            }
            let next_start = lines[take - 1].next_start;
            for broken in lines.into_iter().take(take) {
                builder.add_line(broken.line);
            }
            start = next_start;
            first_line = false;
            cap_lines_remaining = cap_lines_remaining.saturating_sub(take as u8);
            if let Some(existing) = builder.take_for_break() {
                self.finish_page(pages, existing, manuscript, settings);
            }
            let physical_index = pages.len() as u32 + 1;
            *builder = self.begin_body_page(
                physical_index,
                settings,
                PageKind::Body,
                builder.page.chapter_index,
                &builder.page.chapter_title,
            );
        }
    }

    fn shape_runs(
        &mut self,
        runs: &[InlineRun],
        size_pt: f64,
        letter_spacing_em: f64,
        fallback_face: FaceId,
    ) -> ShapedParagraph {
        let text: String = runs.iter().map(|run| run.text.as_str()).collect();
        if text.is_empty() {
            return ShapedParagraph {
                text,
                glyphs: Vec::new(),
                face: fallback_face,
                size_pt,
            };
        }
        let default_face = runs
            .first()
            .map(|run| FaceId::for_family(self.settings.body_font, run.bold, run.italic))
            .unwrap_or(fallback_face);
        let default_attrs = attrs_for(default_face, size_pt, letter_spacing_em);
        let mut metrics = Metrics::new(size_pt as f32, (size_pt * 1.4) as f32);
        metrics.line_height = (size_pt * 1.45) as f32;
        let mut buffer = Buffer::new(&mut self.fonts, metrics);
        buffer.set_size(Some(1_000_000.0), None);
        buffer.set_wrap(Wrap::None);
        let spans: Vec<(&str, Attrs<'_>)> = runs
            .iter()
            .map(|run| {
                let face = FaceId::for_family(self.settings.body_font, run.bold, run.italic);
                (
                    run.text.as_str(),
                    attrs_for(face, size_pt, letter_spacing_em),
                )
            })
            .collect();
        buffer.set_rich_text(spans, &default_attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        let mut glyphs = Vec::new();
        for run in buffer.layout_runs() {
            for glyph in run.glyphs {
                let face =
                    fonts::face_for_font_id(self.fonts.db(), glyph.font_id).unwrap_or(default_face);
                let cluster = text
                    .get(glyph.start..glyph.end)
                    .map(str::to_string)
                    .unwrap_or_default();
                if glyph.glyph_id == 0
                    && !cluster.trim().is_empty()
                    && !self
                        .warnings
                        .iter()
                        .any(|warning| warning.contains("missing from"))
                {
                    self.warnings.push(
                        "Some glyphs are missing from the bundled book fonts; PDF output may show blank glyphs."
                            .to_string(),
                    );
                }
                glyphs.push(RawGlyph {
                    start: glyph.start,
                    end: glyph.end,
                    face,
                    glyph_id: glyph.glyph_id,
                    x: f64::from(glyph.x),
                    w: f64::from(glyph.w),
                    is_space: cluster.chars().all(char::is_whitespace) && !cluster.is_empty(),
                    cluster,
                });
            }
        }
        ShapedParagraph {
            text,
            glyphs,
            face: default_face,
            size_pt,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn break_lines(
        &mut self,
        shaped: &ShapedParagraph,
        start: usize,
        width_pt: f64,
        first_indent_pt: f64,
        cap_indent_pt: f64,
        cap_lines: u8,
        justify: bool,
        hyphenate: bool,
        line_height: f64,
        first_baseline: f64,
        page_x: f64,
        paragraph_id: u64,
        color: [u8; 3],
    ) -> Vec<BrokenLine> {
        let mut lines = Vec::new();
        if shaped.text.is_empty() || start >= shaped.text.len() {
            return lines;
        }
        let mut cursor = start;
        let mut line_index = 0usize;
        while cursor < shaped.text.len() {
            cursor = next_non_space(&shaped.text, cursor);
            if cursor >= shaped.text.len() {
                break;
            }
            let indent = if line_index == 0 {
                first_indent_pt
            } else {
                0.0
            } + if (line_index as u8) < cap_lines {
                cap_indent_pt
            } else {
                0.0
            };
            let available = (width_pt - indent).max(8.0);
            let mut scan = cursor;
            let mut fit: Option<(usize, usize)> = None;
            let mut first_unfit: Option<(usize, usize)> = None;
            while scan < shaped.text.len() {
                let Some(token) = next_token(&shaped.text, scan) else {
                    break;
                };
                let (token_start, token_end, is_space) = (token.start, token.end, token.is_space);
                if is_space {
                    scan = token_end;
                    continue;
                }
                let candidate_width = measure_range(&shaped.glyphs, cursor, token_end);
                if candidate_width <= available {
                    fit = Some((token_end, next_non_space(&shaped.text, token_end)));
                    scan = token_end;
                } else {
                    first_unfit = Some((token_start, token_end));
                    break;
                }
            }

            let mut hyphen_break = false;
            let (line_end, next_start) = if let Some((end, next)) = fit {
                if first_unfit.is_some() {
                    (end, first_unfit.map_or(next, |(word_start, _)| word_start))
                } else if scan >= shaped.text.len() {
                    (trim_end(&shaped.text, end), shaped.text.len())
                } else {
                    (end, next)
                }
            } else if let Some((word_start, word_end)) = first_unfit {
                if hyphenate {
                    if let Some(break_at) =
                        self.best_hyphenation(shaped, cursor, word_start, word_end, available)
                    {
                        hyphen_break = true;
                        (break_at, break_at)
                    } else {
                        (word_end, next_non_space(&shaped.text, word_end))
                    }
                } else {
                    (word_end, next_non_space(&shaped.text, word_end))
                }
            } else {
                (trim_end(&shaped.text, shaped.text.len()), shaped.text.len())
            };

            if line_end <= cursor {
                let mut boundary = cursor + 1;
                while boundary < shaped.text.len() && !shaped.text.is_char_boundary(boundary) {
                    boundary += 1;
                }
                lines.push(make_broken_line(
                    shaped,
                    cursor,
                    boundary,
                    page_x,
                    indent,
                    available,
                    first_baseline + line_index as f64 * line_height,
                    line_height,
                    justify,
                    false,
                    paragraph_id,
                    color,
                ));
                cursor = next_non_space(&shaped.text, boundary);
                line_index += 1;
                continue;
            }

            let last = next_start >= shaped.text.len();
            let hyphen_glyph = if hyphen_break {
                Some(make_hyphen_glyph(
                    shaped,
                    line_end,
                    page_x + indent,
                    first_baseline + line_index as f64 * line_height,
                    shaped.size_pt,
                    color,
                ))
            } else {
                None
            };
            let broken = make_broken_line(
                shaped,
                cursor,
                line_end,
                page_x,
                indent,
                available,
                first_baseline + line_index as f64 * line_height,
                line_height,
                justify && !hyphen_break,
                last,
                paragraph_id,
                color,
            );
            let mut broken = broken;
            if let Some(glyph) = hyphen_glyph {
                let x = broken.line.x_pt + broken.line.width_pt;
                let mut glyph = glyph;
                glyph.x_pt = x;
                broken.line.width_pt += glyph.width_pt;
                broken.line.glyphs.push(glyph.clone());
                broken.line.runs.push(TypesetRun {
                    text: "-".to_string(),
                    font: glyph.face.family(),
                    face: glyph.face,
                    size_pt: glyph.size_pt,
                    italic: glyph.face.italic(),
                    bold: glyph.face.bold(),
                    x_pt: x,
                    width_pt: glyph.width_pt,
                    color,
                });
            }
            lines.push(broken);
            cursor = if hyphen_break {
                line_end
            } else {
                next_start.max(line_end)
            };
            line_index += 1;
        }
        lines
    }

    fn best_hyphenation(
        &mut self,
        shaped: &ShapedParagraph,
        line_start: usize,
        word_start: usize,
        word_end: usize,
        available: f64,
    ) -> Option<usize> {
        let word = shaped.text.get(word_start..word_end)?;
        if word.chars().count() < 5 || !word.chars().all(|character| character.is_alphabetic()) {
            return None;
        }
        let hyphenated = hyphenator().hyphenate(word);
        let face = shaped
            .glyphs
            .iter()
            .find(|glyph| glyph.start >= word_start && glyph.end <= word_end)
            .map_or(shaped.face, |glyph| glyph.face);
        let hyphen_width = fonts::advance_pt(
            face,
            fonts::glyph_id(face, '-').unwrap_or(0),
            shaped.size_pt,
        );
        let mut best = None;
        for break_offset in hyphenated.breaks {
            let absolute = word_start + break_offset;
            if !shaped.text.is_char_boundary(absolute) {
                continue;
            }
            let before = shaped.text[word_start..absolute].chars().count();
            let after = shaped.text[absolute..word_end].chars().count();
            if before < 2 || after < 2 {
                continue;
            }
            let crosses = shaped
                .glyphs
                .iter()
                .any(|glyph| glyph.start < absolute && glyph.end > absolute);
            if crosses {
                continue;
            }
            let width = measure_range(&shaped.glyphs, line_start, absolute);
            if width + hyphen_width <= available {
                best = Some(absolute);
            }
        }
        best
    }
}

#[derive(Clone, Copy, Debug)]
struct ParagraphOptions {
    size_pt: f64,
    first_indent_pt: f64,
    drop_cap_indent_pt: f64,
    drop_cap_lines: u8,
    left_indent_pt: f64,
    start: usize,
    justify: bool,
    color: [u8; 3],
}

struct ShapedParagraph {
    text: String,
    glyphs: Vec<RawGlyph>,
    face: FaceId,
    size_pt: f64,
}

#[derive(Clone, Debug)]
struct RawGlyph {
    start: usize,
    end: usize,
    face: FaceId,
    glyph_id: u16,
    x: f64,
    w: f64,
    is_space: bool,
    cluster: String,
}

struct BrokenLine {
    line: TypesetLine,
    next_start: usize,
}

struct PageBuilder {
    page: TypesetPage,
    text_left: f64,
    text_width: f64,
    text_top: f64,
    text_bottom: f64,
    cursor_y: f64,
    line_height: f64,
    suppress_header: bool,
    show_folio: bool,
    column_indent: f64,
}

impl PageBuilder {
    fn remaining_height(&self) -> f64 {
        (self.text_bottom - self.cursor_y).max(0.0)
    }

    fn remaining_lines(&self) -> usize {
        (self.remaining_height() / self.line_height)
            .floor()
            .max(0.0) as usize
    }

    fn add_line(&mut self, line: TypesetLine) {
        self.cursor_y += line.height_pt;
        self.page.lines.push(line);
    }

    fn take_for_break(&mut self) -> Option<PageBuilder> {
        if self.page.lines.is_empty()
            && self.page.ornaments.is_empty()
            && self.page.rules.is_empty()
            && self.page.drop_cap.is_none()
        {
            return None;
        }
        let mut replacement = PageBuilder {
            page: TypesetPage {
                physical_index: self.page.physical_index + 1,
                folio: Some(self.page.physical_index + 1),
                recto: (self.page.physical_index + 1) % 2 == 1,
                kind: PageKind::Body,
                chapter_index: self.page.chapter_index,
                chapter_title: self.page.chapter_title.clone(),
                header: self.page.header.clone(),
                signature: 0,
                width_pt: self.page.width_pt,
                height_pt: self.page.height_pt,
                lines: Vec::new(),
                ornaments: Vec::new(),
                rules: Vec::new(),
                drop_cap: None,
            },
            text_left: self.text_left,
            text_width: self.text_width,
            text_top: self.text_top,
            text_bottom: self.text_bottom,
            cursor_y: self.text_top,
            line_height: self.line_height,
            suppress_header: false,
            show_folio: true,
            column_indent: self.column_indent,
        };
        std::mem::swap(self, &mut replacement);
        Some(replacement)
    }
}

fn attrs_for<'a>(face: FaceId, size_pt: f64, letter_spacing_em: f64) -> Attrs<'a> {
    let family = Family::Name(face.family().label());
    let mut attrs = Attrs::new()
        .family(family)
        .weight(if face.bold() {
            Weight::BOLD
        } else {
            Weight::NORMAL
        })
        .style(if face.italic() {
            Style::Italic
        } else {
            Style::Normal
        })
        .metrics(Metrics::new(size_pt as f32, (size_pt * 1.45) as f32));
    if letter_spacing_em.abs() > f64::EPSILON {
        attrs = attrs.letter_spacing(letter_spacing_em as f32);
    }
    attrs
}

#[allow(clippy::too_many_arguments)]
fn make_broken_line(
    shaped: &ShapedParagraph,
    start: usize,
    end: usize,
    page_x: f64,
    indent: f64,
    available_width: f64,
    baseline: f64,
    line_height: f64,
    justify: bool,
    last_in_paragraph: bool,
    paragraph_id: u64,
    color: [u8; 3],
) -> BrokenLine {
    let mut raw: Vec<&RawGlyph> = shaped
        .glyphs
        .iter()
        .filter(|glyph| glyph.start >= start && glyph.end <= end)
        .collect();
    if raw.is_empty() {
        if let Some(glyph) = shaped
            .glyphs
            .iter()
            .find(|glyph| glyph.end > start && glyph.start < end)
        {
            raw.push(glyph);
        }
    }
    let first_x = raw.first().map_or(0.0, |glyph| glyph.x);
    let natural_width = raw.last().map_or(0.0, |glyph| glyph.x + glyph.w - first_x);
    let gaps = raw.iter().filter(|glyph| glyph.is_space).count();
    let extra = if justify && !last_in_paragraph && gaps > 0 {
        let delta = available_width - natural_width;
        if delta > 0.0 && delta / gaps as f64 <= shaped.size_pt * 0.62 {
            delta
        } else {
            0.0
        }
    } else {
        0.0
    };
    let per_gap = if gaps > 0 { extra / gaps as f64 } else { 0.0 };
    let mut cumulative = 0.0;
    let mut seen_space = false;
    let mut glyphs = Vec::with_capacity(raw.len());
    let mut runs: Vec<TypesetRun> = Vec::new();
    for raw_glyph in raw {
        if seen_space {
            cumulative += per_gap;
        }
        let x = page_x + indent + (raw_glyph.x - first_x) + cumulative;
        let text = if raw_glyph.cluster.is_empty() {
            shaped
                .text
                .get(raw_glyph.start..raw_glyph.end)
                .map(str::to_string)
                .unwrap_or_default()
        } else {
            raw_glyph.cluster.clone()
        };
        let glyph = TypesetGlyph {
            face: raw_glyph.face,
            glyph_id: raw_glyph.glyph_id,
            x_pt: x,
            y_pt: baseline,
            size_pt: shaped.size_pt,
            width_pt: raw_glyph.w,
            color,
            text: Some(text.clone()),
        };
        if let Some(last) = runs.last_mut() {
            let previous_gap = (x - (last.x_pt + last.width_pt)).abs();
            let is_space = raw_glyph.is_space || text.chars().all(char::is_whitespace);
            let last_is_space = last.text.chars().all(char::is_whitespace);
            if !is_space && !last_is_space && last.face == raw_glyph.face && previous_gap < 0.8 {
                last.text.push_str(&text);
                last.width_pt = x + raw_glyph.w - last.x_pt;
            } else {
                runs.push(TypesetRun {
                    text: text.clone(),
                    font: raw_glyph.face.family(),
                    face: raw_glyph.face,
                    size_pt: shaped.size_pt,
                    italic: raw_glyph.face.italic(),
                    bold: raw_glyph.face.bold(),
                    x_pt: x,
                    width_pt: raw_glyph.w,
                    color,
                });
            }
        } else {
            runs.push(TypesetRun {
                text: text.clone(),
                font: raw_glyph.face.family(),
                face: raw_glyph.face,
                size_pt: shaped.size_pt,
                italic: raw_glyph.face.italic(),
                bold: raw_glyph.face.bold(),
                x_pt: x,
                width_pt: raw_glyph.w,
                color,
            });
        }
        seen_space = raw_glyph.is_space || text.chars().all(char::is_whitespace);
        glyphs.push(glyph);
    }
    BrokenLine {
        line: TypesetLine {
            baseline_pt: baseline,
            x_pt: page_x + indent,
            width_pt: natural_width + extra,
            height_pt: line_height,
            runs,
            glyphs,
            paragraph_id,
            last_in_paragraph,
        },
        next_start: end,
    }
}

fn make_hyphen_glyph(
    shaped: &ShapedParagraph,
    line_end: usize,
    x: f64,
    baseline: f64,
    size_pt: f64,
    color: [u8; 3],
) -> TypesetGlyph {
    let face = shaped
        .glyphs
        .iter()
        .find(|glyph| glyph.start >= line_end || glyph.end > line_end)
        .map_or(shaped.face, |glyph| glyph.face);
    let glyph_id = fonts::glyph_id(face, '-').unwrap_or(0);
    let width = fonts::advance_pt(face, glyph_id, size_pt);
    TypesetGlyph {
        face,
        glyph_id,
        x_pt: x,
        y_pt: baseline,
        size_pt,
        width_pt: width,
        color,
        text: Some("-".to_string()),
    }
}

fn measure_range(glyphs: &[RawGlyph], start: usize, end: usize) -> f64 {
    let mut first: Option<f64> = None;
    let mut last_right: f64 = 0.0;
    for glyph in glyphs {
        if glyph.start >= start && glyph.end <= end {
            if first.is_none() {
                first = Some(glyph.x);
            }
            last_right = last_right.max(glyph.x + glyph.w);
        }
    }
    last_right - first.unwrap_or(0.0)
}

#[derive(Clone, Copy)]
struct Token {
    start: usize,
    end: usize,
    is_space: bool,
}

fn next_token(text: &str, from: usize) -> Option<Token> {
    if from >= text.len() {
        return None;
    }
    let mut cursor = from;
    while cursor < text.len() && !text.is_char_boundary(cursor) {
        cursor += 1;
    }
    let token = text[cursor..].split_word_bounds().next()?;
    let start = cursor;
    let end = cursor + token.len();
    Some(Token {
        start,
        end,
        is_space: token.chars().all(char::is_whitespace),
    })
}

fn next_non_space(text: &str, from: usize) -> usize {
    let mut cursor = from.min(text.len());
    while cursor < text.len() {
        let Some(token) = next_token(text, cursor) else {
            break;
        };
        if token.is_space {
            cursor = token.end;
        } else {
            return token.start;
        }
    }
    cursor
}

fn trim_end(text: &str, end: usize) -> usize {
    let mut end = end.min(text.len());
    while end > 0 {
        let Some(character) = text[..end].chars().next_back() else {
            break;
        };
        if character.is_whitespace() {
            end -= character.len_utf8();
        } else {
            break;
        }
    }
    end
}

fn shift_line_x(line: &mut TypesetLine, dx: f64) {
    line.x_pt += dx;
    for glyph in &mut line.glyphs {
        glyph.x_pt += dx;
    }
    for run in &mut line.runs {
        run.x_pt += dx;
    }
}

fn shift_line(line: &mut TypesetLine, dx: f64, baseline: f64) {
    let dy = baseline - line.baseline_pt;
    line.x_pt += dx;
    line.baseline_pt = baseline;
    for glyph in &mut line.glyphs {
        glyph.x_pt += dx;
        glyph.y_pt += dy;
    }
    for run in &mut line.runs {
        run.x_pt += dx;
    }
}

fn header_template(settings: &TypesetSettings, recto: bool) -> &str {
    if recto {
        &settings.header_recto
    } else {
        &settings.header_verso
    }
}

fn resolve_header(template: &str, title: &str, author: &str, chapter: &str, page: u32) -> String {
    template
        .replace("{title}", title)
        .replace("{author}", author)
        .replace("{chapter}", chapter)
        .replace("{page}", &page.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typeset::{BookManuscript, Chapter, TypesetSettings};

    fn small_manuscript() -> BookManuscript {
        let mut manuscript = BookManuscript::blank();
        manuscript.title = "A Test Book".to_string();
        manuscript.author = "A. Author".to_string();
        manuscript.front_matter.title = "A Test Book".to_string();
        manuscript.front_matter.author = "A. Author".to_string();
        manuscript.front_matter.copyright_page = true;
        let mut chapter = Chapter::new(1, "Chapter One");
        chapter.blocks = vec![
            Block::Paragraph(vec![InlineRun::plain(
                "The quick brown fox jumps over the lazy dog. ".repeat(24),
            )]),
            Block::SceneBreak,
            Block::Paragraph(vec![InlineRun::plain(
                "A short second paragraph after the ornament. ".repeat(12),
            )]),
        ];
        manuscript.chapters = vec![chapter];
        manuscript
    }

    #[test]
    fn pagination_pads_to_signature_multiple() {
        let settings = TypesetSettings {
            signature_sheets: 2,
            signature_padding: true,
            ..TypesetSettings::default()
        };
        let document = paginate(&small_manuscript(), &settings);
        assert!(document.total_pages >= 8);
        assert_eq!(document.total_pages % 8, 0);
        assert_eq!(document.signature_count(), document.total_pages / 8);
    }

    #[test]
    fn unsupported_glyphs_produce_a_warning() {
        let mut manuscript = small_manuscript();
        manuscript.chapters[0].blocks = vec![Block::plain_paragraph("😀😀")];
        let document = paginate(&manuscript, &TypesetSettings::default());
        assert!(document
            .warnings
            .iter()
            .any(|warning| warning.contains("missing from")));
    }

    #[test]
    fn tiny_text_area_terminates_with_a_warning() {
        let mut settings = TypesetSettings {
            signature_padding: false,
            ..TypesetSettings::default()
        };
        settings.trim = crate::typeset::TrimPreset::Custom;
        settings.custom_width_mm = 80.0;
        settings.custom_height_mm = 80.0;
        settings.margin_top_mm = 45.0;
        settings.margin_bottom_mm = 45.0;
        settings.margin_inside_mm = 8.0;
        settings.margin_outside_mm = 8.0;
        let document = paginate(&small_manuscript(), &settings);
        assert!(!document.pages.is_empty());
        assert!(document
            .warnings
            .iter()
            .any(|warning| warning.contains("less than two lines")));
    }

    #[test]
    fn body_pages_carry_folios_and_run_headers() {
        let settings = TypesetSettings::default();
        let document = paginate(&small_manuscript(), &settings);
        let body = document
            .pages
            .iter()
            .find(|page| page.kind == PageKind::Body)
            .expect("body page");
        assert_eq!(body.folio, Some(body.physical_index));
        let text: String = body
            .lines
            .iter()
            .flat_map(|line| line.runs.iter())
            .map(|run| run.text.as_str())
            .collect();
        assert!(text.contains("A Test Book") || text.contains("Chapter One"));
    }

    #[test]
    fn recto_chapters_land_on_odd_physical_pages() {
        let settings = TypesetSettings {
            chapter_start: crate::typeset::ChapterStart::Recto,
            ..TypesetSettings::default()
        };
        let mut manuscript = small_manuscript();
        manuscript.chapters.push(Chapter::new(2, "Chapter Two"));
        manuscript.chapters[1].blocks = vec![Block::plain_paragraph("Second chapter.")];
        let document = paginate(&manuscript, &settings);
        let starts: Vec<u32> = document
            .pages
            .iter()
            .filter(|page| page.kind == PageKind::ChapterStart)
            .map(|page| page.physical_index)
            .collect();
        assert_eq!(starts.len(), 2);
        assert!(starts.iter().all(|index| index % 2 == 1));
    }
}
