//! Typeset Studio: manuscript editor, live verso/recto spread, and inspector.

use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};

use crate::app::FolioFoldApp;
use crate::theme;
use crate::typeset::import::chapter_blocks;
use crate::typeset::{
    layout, Block, BookFont, BookManuscript, Chapter, ChapterStart, PageKind, TitlePageStyle,
    TrimPreset, TypesetController, TypesetDocument, TypesetPage, TypesetSettings,
};

use super::{badge, card, section_title};

pub struct TypesetStudio {
    pub manuscript: BookManuscript,
    pub settings: TypesetSettings,
    pub document: TypesetDocument,
    pub controller: TypesetController,
    pub selected_chapter: usize,
    /// Odd physical page displayed on the right side of the spread. Page 1 is
    /// recto, so the first spread is blank verso + page 1.
    pub spread_right: u32,
    pub zoom: f32,
    pub pan: Vec2,
    pub show_guides: bool,
    repaginate_rx: Option<Receiver<(u64, TypesetDocument)>>,
    repaginating: bool,
}

impl Default for TypesetStudio {
    fn default() -> Self {
        let manuscript = BookManuscript::blank();
        let settings = TypesetSettings::default();
        let document = layout::paginate(&manuscript, &settings);
        Self {
            manuscript,
            settings,
            document,
            controller: TypesetController::default(),
            selected_chapter: 0,
            spread_right: 1,
            zoom: 1.0,
            pan: Vec2::ZERO,
            show_guides: true,
            repaginate_rx: None,
            repaginating: false,
        }
    }
}

impl TypesetStudio {
    pub fn repaginate(&mut self) {
        self.repaginate_rx = None;
        self.repaginating = false;
        self.document = layout::paginate(&self.manuscript, &self.settings);
        self.controller.mark_clean();
        self.controller.set_error(None);
        self.clamp_spread();
    }

    pub fn is_repaginating(&self) -> bool {
        self.repaginating
    }

    pub fn mark_changed(&mut self) {
        self.controller.mark_dirty();
    }

    pub fn tick(&mut self) {
        if let Some(rx) = &self.repaginate_rx {
            match rx.try_recv() {
                Ok((generation, document)) => {
                    self.repaginate_rx = None;
                    self.repaginating = false;
                    if generation == self.controller.generation() {
                        self.document = document;
                        self.controller.set_error(None);
                        self.clamp_spread();
                    }
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.repaginate_rx = None;
                    self.repaginating = false;
                    self.controller.set_error(Some(
                        "The pagination worker stopped unexpectedly.".to_string(),
                    ));
                }
            }
        }
        if self.repaginating {
            return;
        }
        if let Some(generation) = self.controller.take_due() {
            let manuscript = self.manuscript.clone();
            let settings = self.settings.clone();
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let document = layout::paginate(&manuscript, &settings);
                let _ = tx.send((generation, document));
            });
            self.repaginate_rx = Some(rx);
            self.repaginating = true;
        }
    }

    pub fn wait_time(&self) -> Option<std::time::Duration> {
        self.controller
            .is_dirty()
            .then(|| std::time::Duration::from_millis(60))
    }

    pub fn selected_chapter(&self) -> Option<&crate::typeset::Chapter> {
        self.manuscript.chapters.get(self.selected_chapter)
    }

    pub fn selected_chapter_mut(&mut self) -> Option<&mut crate::typeset::Chapter> {
        self.manuscript.chapters.get_mut(self.selected_chapter)
    }

    pub fn total_words(&self) -> usize {
        self.manuscript
            .chapters
            .iter()
            .flat_map(|chapter| chapter.blocks.iter())
            .map(block_text)
            .map(|text| text.split_whitespace().count())
            .sum()
    }

    fn clamp_spread(&mut self) {
        if self.document.total_pages == 0 {
            self.spread_right = 1;
            return;
        }
        let max_right = max_spread_right(self.document.total_pages);
        if self.spread_right == 0 {
            self.spread_right = 1;
        }
        if self.spread_right.is_multiple_of(2) {
            self.spread_right += 1;
        }
        self.spread_right = self.spread_right.clamp(1, max_right);
    }
}

fn max_spread_right(total_pages: u32) -> u32 {
    if total_pages == 0 {
        1
    } else if total_pages.is_multiple_of(2) {
        total_pages + 1
    } else {
        total_pages
    }
}

fn block_text(block: &Block) -> String {
    match block {
        Block::Paragraph(runs) | Block::BlockQuote(runs) | Block::Heading { runs, .. } => {
            runs.iter().map(|run| run.text.as_str()).collect()
        }
        Block::SceneBreak | Block::HorizontalRule => String::new(),
    }
}

pub fn left_panel(app: &mut FolioFoldApp, ui: &mut Ui) {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(6.0);
            import_card(app, ui);
            ui.add_space(8.0);
            book_metadata_card(app, ui);
            ui.add_space(8.0);
            front_matter_card(app, ui);
            ui.add_space(8.0);
            chapters_card(app, ui);
            ui.add_space(10.0);
        });
}

fn import_card(app: &mut FolioFoldApp, ui: &mut Ui) {
    section_title(ui, "Manuscript", Some("IMPORT"));
    card(ui, |ui| {
        ui.horizontal(|ui| {
            if ui
                .add(egui::Button::new(RichText::new("Import EPUB").size(10.0)))
                .clicked()
            {
                app.import_typeset_dialog(crate::app::BookImportKind::Epub);
            }
            if ui
                .add(egui::Button::new(
                    RichText::new("Import MD / TXT").size(10.0),
                ))
                .clicked()
            {
                app.import_typeset_dialog(crate::app::BookImportKind::Text);
            }
        });
        ui.horizontal(|ui| {
            if ui
                .add(egui::Button::new(
                    RichText::new("New blank book").size(10.0),
                ))
                .clicked()
            {
                app.new_typeset_book();
            }
            ui.label(
                RichText::new(format!(
                    "{} chapters · {} words",
                    app.typeset.manuscript.chapters.len(),
                    app.typeset.total_words()
                ))
                .size(8.5)
                .color(theme::FAINT),
            );
        });
        ui.label(
            RichText::new(
                "EPUB, CommonMark, and plain text are normalized into editable chapters.",
            )
            .size(8.5)
            .color(theme::FAINT),
        );
    });
}

fn book_metadata_card(app: &mut FolioFoldApp, ui: &mut Ui) {
    let mut changed = false;
    section_title(ui, "Book metadata", Some("TITLE / AUTHOR"));
    card(ui, |ui| {
        let studio = &mut app.typeset;
        let manuscript = &mut studio.manuscript;
        let front = &mut manuscript.front_matter;
        let old_title = manuscript.title.clone();
        let old_subtitle = manuscript.subtitle.clone();
        let old_author = manuscript.author.clone();
        let old_imprint = manuscript.imprint.clone();

        if text_row(ui, "Title", &mut manuscript.title) {
            if front.title.is_empty() || front.title == old_title {
                front.title = manuscript.title.clone();
            }
            changed = true;
        }
        if text_row(ui, "Subtitle", &mut manuscript.subtitle) {
            if front.subtitle.is_empty() || front.subtitle == old_subtitle {
                front.subtitle = manuscript.subtitle.clone();
            }
            changed = true;
        }
        if text_row(ui, "Author", &mut manuscript.author) {
            if front.author.is_empty() || front.author == old_author {
                front.author = manuscript.author.clone();
            }
            changed = true;
        }
        if text_row(ui, "Imprint", &mut manuscript.imprint) {
            if front.imprint.is_empty() || front.imprint == old_imprint {
                front.imprint = manuscript.imprint.clone();
            }
            changed = true;
        }
    });
    if changed {
        app.typeset.mark_changed();
        app.mark_project_dirty();
    }
}

fn front_matter_card(app: &mut FolioFoldApp, ui: &mut Ui) {
    let mut changed = false;
    section_title(ui, "Front matter & colophon", Some("DESIGN"));
    card(ui, |ui| {
        egui::CollapsingHeader::new(
            RichText::new("Title, copyright & dedication")
                .strong()
                .size(10.0)
                .color(theme::TEXT),
        )
        .id_salt("typeset-front-matter")
        .default_open(false)
        .show(ui, |ui| {
            let studio = &mut app.typeset;
            let front = &mut studio.manuscript.front_matter;
            ui.horizontal(|ui| {
                changed |= ui
                    .checkbox(&mut front.half_title, RichText::new("Half-title").size(9.0))
                    .changed();
                changed |= ui
                    .checkbox(&mut front.title_page, RichText::new("Title page").size(9.0))
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut front.copyright_page,
                        RichText::new("Copyright page").size(9.0),
                    )
                    .changed();
            });
            egui::ComboBox::from_id_salt("title-page-style")
                .selected_text(front.title_style.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for style in TitlePageStyle::ALL {
                        changed |= ui
                            .selectable_value(&mut front.title_style, style, style.label())
                            .changed();
                    }
                });
            changed |= text_row(ui, "Title", &mut front.title);
            changed |= text_row(ui, "Subtitle", &mut front.subtitle);
            changed |= text_row(ui, "Author", &mut front.author);
            changed |= text_row(ui, "Source / fandom credit", &mut front.source_credit);
            changed |= text_row(ui, "Ornament", &mut front.ornament);
            changed |= text_row(ui, "Imprint", &mut front.imprint);
            changed |= text_row(ui, "Imprint year", &mut front.imprint_year);
            changed |= text_row(ui, "Source author", &mut front.source_author);
            changed |= text_row(ui, "Source URL", &mut front.source_url);
            changed |= text_row(ui, "Edition notice", &mut front.edition_notice);
            changed |= text_row(ui, "Typeset by", &mut front.typeset_by);
            changed |= text_row(ui, "Dedication", &mut front.dedication);
            changed |= text_area_row(ui, "Disclaimer", &mut front.disclaimer, 3);
            if ui
                .button(RichText::new("Copy book title/author into title page").size(9.0))
                .clicked()
            {
                front.title = studio.manuscript.title.clone();
                front.subtitle = studio.manuscript.subtitle.clone();
                front.author = studio.manuscript.author.clone();
                changed = true;
            }
        });
        ui.add_space(4.0);
        let studio = &mut app.typeset;
        let colophon = &mut studio.manuscript.front_matter.colophon;
        egui::CollapsingHeader::new(
            RichText::new("Colophon")
                .strong()
                .size(10.0)
                .color(theme::TEXT),
        )
        .id_salt("typeset-colophon")
        .default_open(false)
        .show(ui, |ui| {
            changed |= ui
                .checkbox(
                    &mut colophon.enabled,
                    RichText::new("Include colophon").size(9.0),
                )
                .changed();
            changed |= text_row(ui, "Typeface", &mut colophon.typeface);
            changed |= text_row(ui, "Paper stock", &mut colophon.paper_stock);
            changed |= text_row(ui, "Binding", &mut colophon.binding);
            changed |= text_row(ui, "Completion date", &mut colophon.completion_date);
            changed |= text_row(ui, "Location", &mut colophon.location);
            changed |= text_row(ui, "Software credit", &mut colophon.software_credit);
            changed |= text_area_row(ui, "Additional text", &mut colophon.custom_text, 3);
        });
    });
    if changed {
        app.typeset.mark_changed();
        app.mark_project_dirty();
    }
}

fn chapters_card(app: &mut FolioFoldApp, ui: &mut Ui) {
    let mut changed = false;
    section_title(ui, "Chapters & editor", Some("MARKDOWN"));
    card(ui, |ui| {
        let studio = &mut app.typeset;
        if studio.manuscript.chapters.is_empty() {
            studio
                .manuscript
                .chapters
                .push(crate::typeset::Chapter::new(1, "Chapter One"));
            studio.selected_chapter = 0;
        }
        let selected = studio
            .selected_chapter
            .min(studio.manuscript.chapters.len().saturating_sub(1));
        let mut select = None;
        let mut up = None;
        let mut down = None;
        let mut remove = None;
        let mut duplicate = None;
        for (index, chapter) in studio.manuscript.chapters.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(
                        index == selected,
                        RichText::new(format!("{}. {}", index + 1, chapter.title))
                            .size(9.5)
                            .color(if index == selected {
                                theme::TEXT
                            } else {
                                theme::MUTED
                            }),
                    )
                    .clicked()
                {
                    select = Some(index);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            index + 1 < studio.manuscript.chapters.len(),
                            egui::Button::new("Dn").small(),
                        )
                        .clicked()
                    {
                        down = Some(index);
                    }
                    if ui
                        .add_enabled(index > 0, egui::Button::new("Up").small())
                        .clicked()
                    {
                        up = Some(index);
                    }
                });
            });
        }
        ui.horizontal(|ui| {
            if ui
                .button(RichText::new("+ Add chapter").size(9.0))
                .clicked()
            {
                let id = studio.manuscript.next_chapter_id();
                studio
                    .manuscript
                    .chapters
                    .push(crate::typeset::Chapter::new(id, "New Chapter"));
                studio.selected_chapter = studio.manuscript.chapters.len() - 1;
                changed = true;
            }
            if ui
                .add_enabled(
                    !studio.manuscript.chapters.is_empty(),
                    egui::Button::new(RichText::new("Duplicate").size(9.0)),
                )
                .clicked()
            {
                duplicate = Some(selected);
            }
            if ui
                .add_enabled(
                    studio.manuscript.chapters.len() > 1,
                    egui::Button::new(RichText::new("Delete").size(9.0)),
                )
                .clicked()
            {
                remove = Some(selected);
            }
        });
        if let Some(index) = select {
            studio.selected_chapter = index;
        }
        if let Some(index) = up {
            studio.manuscript.chapters.swap(index, index - 1);
            studio.selected_chapter = index - 1;
            changed = true;
        }
        if let Some(index) = down {
            studio.manuscript.chapters.swap(index, index + 1);
            studio.selected_chapter = index + 1;
            changed = true;
        }
        if let Some(index) = duplicate {
            if let Some(source) = studio.manuscript.chapters.get(index).cloned() {
                let id = studio.manuscript.next_chapter_id();
                let mut copy = source;
                copy.id = id;
                copy.title = format!("{} (copy)", copy.title);
                studio.manuscript.chapters.insert(index + 1, copy);
                studio.selected_chapter = index + 1;
                changed = true;
            }
        }
        if let Some(index) = remove {
            if studio.manuscript.chapters.len() > 1 {
                studio.manuscript.chapters.remove(index);
                studio.selected_chapter = studio
                    .selected_chapter
                    .min(studio.manuscript.chapters.len().saturating_sub(1));
                changed = true;
            }
        }

        ui.separator();
        let selected = studio
            .selected_chapter
            .min(studio.manuscript.chapters.len().saturating_sub(1));
        if let Some(chapter) = studio.manuscript.chapters.get_mut(selected) {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Title").size(9.0).color(theme::MUTED));
                let mut title = chapter.title.clone();
                if ui
                    .add(egui::TextEdit::singleline(&mut title).desired_width(ui.available_width()))
                    .changed()
                {
                    set_chapter_title(chapter, title);
                    changed = true;
                }
            });
            ui.add_space(3.0);
            let editor_id = ui.make_persistent_id(("typeset-chapter-editor", chapter.id));
            let mut markdown_changed = false;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(egui::Button::new(RichText::new("B").strong().size(10.0)))
                    .on_hover_text("Append bold text")
                    .clicked()
                {
                    chapter.markdown.push_str("**bold text**");
                    markdown_changed = true;
                }
                if ui
                    .add(egui::Button::new(RichText::new("I").italics().size(10.0)))
                    .on_hover_text("Append italic text")
                    .clicked()
                {
                    chapter.markdown.push_str("*italic text*");
                    markdown_changed = true;
                }
                if ui
                    .add(egui::Button::new(RichText::new("❦ Scene break").size(9.0)))
                    .clicked()
                {
                    chapter.markdown.push_str("\n\n***\n\n");
                    markdown_changed = true;
                }
                if ui
                    .add(egui::Button::new(RichText::new("Paste").size(9.0)))
                    .on_hover_text("Paste clipboard text at the editor cursor")
                    .clicked()
                {
                    if let Some(text) = crate::clipboard::read_text() {
                        markdown_changed |=
                            paste_into_editor(ui.ctx(), editor_id, &mut chapter.markdown, &text);
                    }
                }
                let mut drop_cap = studio.settings.drop_cap;
                if ui
                    .add(egui::Button::new(
                        RichText::new("Drop cap").size(9.0).color(if drop_cap {
                            theme::ACCENT
                        } else {
                            theme::MUTED
                        }),
                    ))
                    .clicked()
                {
                    drop_cap = !drop_cap;
                    studio.settings.drop_cap = drop_cap;
                    changed = true;
                }
            });
            if markdown_changed {
                refresh_chapter_from_markdown(chapter);
                changed = true;
            }
            let editor = egui::TextEdit::multiline(&mut chapter.markdown)
                .id(editor_id)
                .font(FontId::monospace(10.5))
                .desired_rows(16)
                .desired_width(f32::INFINITY)
                .hint_text("Write in Markdown. Headings, *emphasis*, **strong**, blockquotes, and *** scene breaks are supported.");
            if ui.add(editor).changed() {
                refresh_chapter_from_markdown(chapter);
                changed = true;
            }
        }
    });
    if changed {
        app.typeset.mark_changed();
        app.mark_project_dirty();
    }
}

fn markdown_chapter_title(markdown: &str) -> Option<String> {
    markdown.lines().find_map(|line| {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("# ") {
            Some(rest.trim().to_string())
        } else {
            trimmed
                .strip_prefix("## ")
                .map(|rest| rest.trim().to_string())
        }
    })
}

fn set_chapter_title(chapter: &mut Chapter, title: String) {
    let title = title.trim().to_string();
    if title.is_empty() {
        return;
    }
    if let Some((start, end, level, indent)) = first_markdown_heading(&chapter.markdown) {
        let replacement = format!("{indent}{} {title}", "#".repeat(level));
        chapter.markdown.replace_range(start..end, &replacement);
    } else {
        chapter.markdown = format!("# {title}\n\n{}", chapter.markdown);
    }
    chapter.title = title;
    chapter.blocks = chapter_blocks(&chapter.markdown, &chapter.title);
}

fn first_markdown_heading(markdown: &str) -> Option<(usize, usize, usize, &str)> {
    let mut offset = 0;
    for line in markdown.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        let trimmed = content.trim_start();
        let level = trimmed
            .chars()
            .take_while(|character| *character == '#')
            .count();
        if (1..=2).contains(&level) && trimmed.chars().nth(level) == Some(' ') {
            let indent_len = content.len() - trimmed.len();
            return Some((
                offset + indent_len,
                offset + content.len(),
                level,
                &content[..indent_len],
            ));
        }
        offset += line.len();
    }
    None
}

fn refresh_chapter_from_markdown(chapter: &mut Chapter) {
    if let Some(title) = markdown_chapter_title(&chapter.markdown) {
        chapter.title = title;
    }
    chapter.blocks = chapter_blocks(&chapter.markdown, &chapter.title);
}

fn char_to_byte_index(text: &str, char_index: usize) -> usize {
    if char_index == 0 {
        return 0;
    }
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte_index, _)| byte_index)
}

fn paste_into_editor(
    ctx: &egui::Context,
    editor_id: egui::Id,
    text: &mut String,
    clipboard: &str,
) -> bool {
    if clipboard.is_empty() {
        return false;
    }
    let state = egui::widgets::text_edit::TextEditState::load(ctx, editor_id);
    let Some(mut state) = state else {
        text.push_str(clipboard);
        return true;
    };
    let Some(range) = state.cursor.char_range() else {
        text.push_str(clipboard);
        return true;
    };
    let sorted = range.as_sorted_char_range();
    let start_char = sorted.start.0.min(text.chars().count());
    let end_char = sorted.end.0.min(text.chars().count()).max(start_char);
    let start_byte = char_to_byte_index(text, start_char);
    let end_byte = char_to_byte_index(text, end_char);
    text.replace_range(start_byte..end_byte, clipboard);
    let new_cursor = start_char + clipboard.chars().count();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(new_cursor),
        )));
    state.store(ctx, editor_id);
    ctx.memory_mut(|memory| memory.request_focus(editor_id));
    true
}

fn text_row(ui: &mut Ui, label: &str, value: &mut String) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(8.5).color(theme::MUTED));
        changed = ui
            .add(
                egui::TextEdit::singleline(value)
                    .desired_width(ui.available_width())
                    .font(FontId::proportional(9.5)),
            )
            .changed();
    });
    changed
}

fn text_area_row(ui: &mut Ui, label: &str, value: &mut String, rows: usize) -> bool {
    ui.label(RichText::new(label).size(8.5).color(theme::MUTED));
    ui.add(
        egui::TextEdit::multiline(value)
            .desired_rows(rows)
            .desired_width(f32::INFINITY)
            .font(FontId::proportional(9.5)),
    )
    .changed()
}

pub fn right_panel(app: &mut FolioFoldApp, ui: &mut Ui) {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(6.0);
            actions_card(app, ui);
            ui.add_space(8.0);
            typography_card(app, ui);
            ui.add_space(8.0);
            page_card(app, ui);
            ui.add_space(10.0);
        });
}

fn typography_card(app: &mut FolioFoldApp, ui: &mut Ui) {
    let mut changed = false;
    section_title(ui, "Typography", Some("LIVE"));
    card(ui, |ui| {
        let studio = &mut app.typeset;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Face").size(8.5).color(theme::MUTED));
            egui::ComboBox::from_id_salt("typeset-body-font")
                .selected_text(studio.settings.body_font.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for font in BookFont::ALL {
                        changed |= ui
                            .selectable_value(&mut studio.settings.body_font, font, font.label())
                            .changed();
                    }
                });
        });
        changed |= slider_row(
            ui,
            "Size",
            &mut studio.settings.font_size_pt,
            8.0..=18.0,
            " pt",
            1,
        );
        changed |= slider_row(
            ui,
            "Leading",
            &mut studio.settings.leading,
            1.05..=1.9,
            "×",
            2,
        );
        changed |= slider_row(
            ui,
            "First-line indent",
            &mut studio.settings.first_line_indent_em,
            0.0..=3.0,
            " em",
            2,
        );
        ui.horizontal(|ui| {
            changed |= ui
                .checkbox(
                    &mut studio.settings.justify,
                    RichText::new("Justify").size(9.0),
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut studio.settings.hyphenate,
                    RichText::new("Hyphenate").size(9.0),
                )
                .changed();
        });
        ui.horizontal(|ui| {
            changed |= ui
                .checkbox(
                    &mut studio.settings.drop_cap,
                    RichText::new("Drop caps").size(9.0),
                )
                .changed();
            if studio.settings.drop_cap {
                let mut lines = i32::from(studio.settings.drop_cap_lines);
                if ui
                    .add(egui::DragValue::new(&mut lines).range(2..=3).speed(1.0))
                    .changed()
                {
                    studio.settings.drop_cap_lines = lines as u8;
                    changed = true;
                }
                ui.label(RichText::new("lines").size(8.0).color(theme::FAINT));
            }
        });
        changed |= text_row(ui, "Scene ornament", &mut studio.settings.scene_break);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Chapter starts")
                    .size(8.5)
                    .color(theme::MUTED),
            );
            egui::ComboBox::from_id_salt("typeset-chapter-start")
                .selected_text(studio.settings.chapter_start.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for mode in ChapterStart::ALL {
                        changed |= ui
                            .selectable_value(
                                &mut studio.settings.chapter_start,
                                mode,
                                mode.label(),
                            )
                            .changed();
                    }
                });
        });
    });
    if changed {
        app.typeset.mark_changed();
        app.mark_project_dirty();
    }
}

fn page_card(app: &mut FolioFoldApp, ui: &mut Ui) {
    let mut changed = false;
    section_title(ui, "Page & margins", Some("PRINT"));
    card(ui, |ui| {
        let studio = &mut app.typeset;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Trim").size(8.5).color(theme::MUTED));
            egui::ComboBox::from_id_salt("typeset-trim")
                .selected_text(studio.settings.trim.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for preset in TrimPreset::ALL {
                        changed |= ui
                            .selectable_value(&mut studio.settings.trim, preset, preset.label())
                            .changed();
                    }
                });
        });
        if studio.settings.trim == TrimPreset::Custom {
            changed |= slider_row(
                ui,
                "Width",
                &mut studio.settings.custom_width_mm,
                80.0..=300.0,
                " mm",
                1,
            );
            changed |= slider_row(
                ui,
                "Height",
                &mut studio.settings.custom_height_mm,
                80.0..=400.0,
                " mm",
                1,
            );
        }
        changed |= slider_row(
            ui,
            "Inside gutter",
            &mut studio.settings.margin_inside_mm,
            8.0..=45.0,
            " mm",
            1,
        );
        changed |= slider_row(
            ui,
            "Outside",
            &mut studio.settings.margin_outside_mm,
            8.0..=40.0,
            " mm",
            1,
        );
        changed |= slider_row(
            ui,
            "Top",
            &mut studio.settings.margin_top_mm,
            8.0..=45.0,
            " mm",
            1,
        );
        changed |= slider_row(
            ui,
            "Bottom",
            &mut studio.settings.margin_bottom_mm,
            8.0..=45.0,
            " mm",
            1,
        );
        ui.separator();
        changed |= text_row(ui, "Verso header", &mut studio.settings.header_verso);
        changed |= text_row(ui, "Recto header", &mut studio.settings.header_recto);
        ui.label(
            RichText::new("Tokens: {title} {author} {chapter} {page}")
                .size(8.0)
                .color(theme::FAINT),
        );
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Signature sheets")
                    .size(8.5)
                    .color(theme::MUTED),
            );
            let mut sheets = i32::try_from(studio.settings.signature_sheets).unwrap_or(4);
            if ui
                .add(egui::DragValue::new(&mut sheets).range(1..=16).speed(1.0))
                .changed()
            {
                studio.settings.signature_sheets = sheets.max(1) as u32;
                changed = true;
            }
            ui.label(
                RichText::new(format!(
                    "{} pages/sig",
                    studio.settings.signature_sheets * 4
                ))
                .size(8.0)
                .color(theme::FAINT),
            );
        });
        changed |= ui
            .checkbox(
                &mut studio.settings.signature_padding,
                RichText::new("Pad to whole signatures").size(9.0),
            )
            .changed();
    });
    if changed {
        app.typeset.mark_changed();
        app.mark_project_dirty();
    }
}

fn actions_card(app: &mut FolioFoldApp, ui: &mut Ui) {
    section_title(ui, "Finish", Some("HANDOFF"));
    let (pages, signatures, trim_width, trim_height, warnings, error) = {
        let studio = &app.typeset;
        (
            studio.document.total_pages,
            studio.document.signature_count(),
            studio.document.trim_width_mm,
            studio.document.trim_height_mm,
            studio.document.warnings.clone(),
            studio.controller.last_error().map(str::to_string),
        )
    };
    card(ui, |ui| {
        ui.horizontal(|ui| {
            badge(
                ui,
                &format!("{pages} pp"),
                Color32::from_rgb(24, 34, 44),
                theme::ACCENT,
            );
            badge(
                ui,
                &format!(
                    "{} sig{}",
                    signatures,
                    if signatures == 1 { "" } else { "s" }
                ),
                Color32::from_rgb(26, 34, 47),
                theme::MUTED,
            );
            badge(
                ui,
                &format!("{trim_width:.1} × {trim_height:.1} mm"),
                Color32::from_rgb(26, 34, 47),
                theme::MUTED,
            );
        });
        for warning in &warnings {
            ui.label(RichText::new(warning).size(8.5).color(theme::WARNING));
        }
        ui.add_space(4.0);
        let send = egui::Button::new(RichText::new("Send to Imposition").strong().size(11.5))
            .fill(theme::ACCENT_DIM)
            .min_size(Vec2::new(ui.available_width(), 32.0));
        if ui.add_enabled(!app.typeset_handoff_pending, send).clicked() {
            app.send_typeset_to_imposition();
        }
        let export = egui::Button::new(RichText::new("Export Interior PDF").size(11.0))
            .min_size(Vec2::new(ui.available_width(), 30.0));
        if ui.add_enabled(!app.typeset_exporting, export).clicked() {
            app.start_typeset_export_dialog();
        }
        if app.typeset_exporting {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(12.0).color(theme::ACCENT));
                ui.label(
                    RichText::new("Writing interior PDF…")
                        .size(8.5)
                        .color(theme::MUTED),
                );
            });
        } else if app.typeset_handoff_pending {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(12.0).color(theme::ACCENT));
                ui.label(
                    RichText::new("Preparing imposition handoff…")
                        .size(8.5)
                        .color(theme::MUTED),
                );
            });
        }
        if let Some(error) = error {
            ui.label(RichText::new(error).size(8.5).color(theme::ERROR));
        }
    });
}

fn slider_row(
    ui: &mut Ui,
    label: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    suffix: &str,
    decimals: usize,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(8.5).color(theme::MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            changed = ui
                .add(
                    egui::Slider::new(value, range)
                        .fixed_decimals(decimals)
                        .suffix(suffix),
                )
                .changed();
        });
    });
    changed
}

pub fn preview_panel(app: &mut FolioFoldApp, ui: &mut Ui) {
    let mut nav = None;
    ui.horizontal(|ui| {
        if ui.button("Prev").clicked() {
            nav = Some(app.typeset.spread_right.saturating_sub(2).max(1));
        }
        let label = if app.typeset.spread_right <= 1 {
            "Opening · verso blank / recto 1".to_string()
        } else if app.typeset.spread_right > app.typeset.document.total_pages {
            format!("Verso {} / blank recto", app.typeset.document.total_pages)
        } else {
            format!(
                "Verso {} / Recto {}",
                app.typeset.spread_right - 1,
                app.typeset.spread_right
            )
        };
        ui.label(RichText::new(label).size(9.0).color(theme::MUTED));
        if ui.button("Next").clicked() {
            nav = Some(
                (app.typeset.spread_right + 2)
                    .min(max_spread_right(app.typeset.document.total_pages)),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("Fit").clicked() {
                app.typeset.zoom = 1.0;
                app.typeset.pan = Vec2::ZERO;
            }
            changed_zoom(ui, &mut app.typeset.zoom);
            ui.checkbox(
                &mut app.typeset.show_guides,
                RichText::new("Guides").size(9.0),
            );
        });
    });
    if let Some(page) = nav {
        app.typeset.spread_right = if page % 2 == 0 { page + 1 } else { page };
    }
    ui.add_space(4.0);
    spread_canvas(app, ui);
}

fn changed_zoom(ui: &mut Ui, zoom: &mut f32) {
    let mut value = *zoom;
    if ui
        .add(
            egui::Slider::new(&mut value, 0.5..=2.5)
                .show_value(false)
                .fixed_decimals(2),
        )
        .changed()
    {
        *zoom = value;
    }
    ui.label(
        RichText::new(format!("{:.0}%", *zoom * 100.0))
            .size(8.5)
            .color(theme::FAINT),
    );
}

fn spread_canvas(app: &mut FolioFoldApp, ui: &mut Ui) {
    let available = ui.available_size();
    let response = ui.allocate_response(available, Sense::click_and_drag());
    let painter = ui.painter_at(response.rect);
    painter.rect_filled(response.rect, 0.0, theme::BG);
    if response.dragged() {
        app.typeset.pan += response.drag_delta();
    }

    let document = &app.typeset.document;
    if document.pages.is_empty() {
        painter.text(
            response.rect.center(),
            Align2::CENTER_CENTER,
            "Import a manuscript to begin setting type.",
            FontId::proportional(14.0),
            theme::MUTED,
        );
        return;
    }
    let total_pages = document.total_pages;
    let right_index = app.typeset.spread_right.max(1);
    let show_right = right_index <= total_pages && !right_index.is_multiple_of(2);
    let left_index = if right_index > total_pages {
        (total_pages > 0).then_some(total_pages)
    } else if right_index > 1 {
        Some(right_index - 1)
    } else {
        None
    };
    let page_w = document.pages[0].width_pt as f32;
    let page_h = document.pages[0].height_pt as f32;
    let usable = response.rect.shrink2(Vec2::new(28.0, 38.0));
    let max_scale_x = (usable.width() - 26.0) / (page_w * 2.0);
    let max_scale_y = usable.height() / page_h;
    let fit_scale = max_scale_x.min(max_scale_y).max(0.05);
    let scale = fit_scale * app.typeset.zoom;
    let gap = 26.0;
    let total_w = page_w * scale * 2.0 + gap;
    let total_h = page_h * scale;
    let mut origin = Pos2::new(
        response.rect.center().x - total_w * 0.5,
        response.rect.center().y - total_h * 0.5,
    ) + app.typeset.pan;

    if let Some(index) = left_index {
        let page = &document.pages[index as usize - 1];
        draw_page(
            app,
            painter.clone(),
            page,
            Rect::from_min_size(origin, Vec2::new(page_w * scale, page_h * scale)),
            scale,
        );
        draw_page_caption(
            painter.clone(),
            origin,
            page,
            "VERSO",
            Some(&document.signature_boundary_label(page.signature)),
        );
        origin.x += page_w * scale + gap;
    } else {
        let placeholder = Rect::from_min_size(origin, Vec2::new(page_w * scale, page_h * scale));
        painter.rect_filled(placeholder, 2.0, theme::PANEL);
        painter.rect_stroke(
            placeholder,
            2.0,
            Stroke::new(1.0, theme::BORDER_FAINT),
            StrokeKind::Inside,
        );
        painter.text(
            placeholder.center(),
            Align2::CENTER_CENTER,
            "BLANK VERSO",
            FontId::proportional(11.0),
            theme::FAINT,
        );
        origin.x += page_w * scale + gap;
    }
    if show_right {
        if let Some(page) = document.pages.get(right_index as usize - 1) {
            draw_page(
                app,
                painter.clone(),
                page,
                Rect::from_min_size(origin, Vec2::new(page_w * scale, page_h * scale)),
                scale,
            );
            draw_page_caption(
                painter.clone(),
                origin,
                page,
                "RECTO",
                Some(&document.signature_boundary_label(page.signature)),
            );
        }
    } else {
        let placeholder = Rect::from_min_size(origin, Vec2::new(page_w * scale, page_h * scale));
        painter.rect_filled(placeholder, 2.0, theme::PANEL);
        painter.rect_stroke(
            placeholder,
            2.0,
            Stroke::new(1.0, theme::BORDER_FAINT),
            StrokeKind::Inside,
        );
        painter.text(
            placeholder.center(),
            Align2::CENTER_CENTER,
            "BLANK RECTO",
            FontId::proportional(11.0),
            theme::FAINT,
        );
    }
}

fn draw_page(
    app: &FolioFoldApp,
    painter: egui::Painter,
    page: &TypesetPage,
    rect: Rect,
    scale: f32,
) {
    let painter = painter.with_clip_rect(rect);
    painter.rect_filled(
        rect.translate(Vec2::new(3.0, 4.0)),
        2.0,
        Color32::from_rgba_unmultiplied(0, 0, 0, 90),
    );
    painter.rect_filled(rect, 2.0, theme::PAPER);
    painter.rect_stroke(
        rect,
        2.0,
        Stroke::new(1.0, theme::PAPER_EDGE),
        StrokeKind::Inside,
    );

    if app.typeset.show_guides && page.kind != PageKind::Blank {
        let settings = &app.typeset.settings;
        let inside = settings.margin_inside_mm as f32 * crate::layout::PT_PER_MM as f32;
        let outside = settings.margin_outside_mm as f32 * crate::layout::PT_PER_MM as f32;
        let top = settings.margin_top_mm as f32 * crate::layout::PT_PER_MM as f32;
        let bottom = settings.margin_bottom_mm as f32 * crate::layout::PT_PER_MM as f32;
        let (left, right) = if page.recto {
            (inside, outside)
        } else {
            (outside, inside)
        };
        let text_rect = Rect::from_min_max(
            Pos2::new(rect.left() + left * scale, rect.top() + top * scale),
            Pos2::new(rect.right() - right * scale, rect.bottom() - bottom * scale),
        );
        let guide = Color32::from_rgba_unmultiplied(77, 208, 200, 70);
        painter.rect_stroke(text_rect, 0.0, Stroke::new(1.0, guide), StrokeKind::Inside);
        let baseline = settings.line_height_pt() as f32 * scale;
        let mut y = text_rect.top() + settings.font_size_pt as f32 * 0.78 * scale;
        while y < text_rect.bottom() {
            painter.line_segment(
                [
                    Pos2::new(text_rect.left(), y),
                    Pos2::new(text_rect.right(), y),
                ],
                Stroke::new(0.5, Color32::from_rgba_unmultiplied(77, 208, 200, 22)),
            );
            y += baseline;
        }
        if page.recto {
            painter.line_segment(
                [
                    Pos2::new(rect.left() + inside * scale, rect.top()),
                    Pos2::new(rect.left() + inside * scale, rect.bottom()),
                ],
                Stroke::new(0.8, Color32::from_rgba_unmultiplied(255, 184, 76, 80)),
            );
        } else {
            painter.line_segment(
                [
                    Pos2::new(rect.right() - inside * scale, rect.top()),
                    Pos2::new(rect.right() - inside * scale, rect.bottom()),
                ],
                Stroke::new(0.8, Color32::from_rgba_unmultiplied(255, 184, 76, 80)),
            );
        }
    }

    for rule in &page.rules {
        painter.line_segment(
            [
                Pos2::new(
                    rect.left() + rule.x1_pt as f32 * scale,
                    rect.top() + rule.y1_pt as f32 * scale,
                ),
                Pos2::new(
                    rect.left() + rule.x2_pt as f32 * scale,
                    rect.top() + rule.y2_pt as f32 * scale,
                ),
            ],
            Stroke::new(
                (rule.width_pt as f32 * scale).max(0.5),
                Color32::from_rgb(rule.color[0], rule.color[1], rule.color[2]),
            ),
        );
    }
    for line in page.lines.iter().chain(page.ornaments.iter()) {
        for run in &line.runs {
            let color = Color32::from_rgb(run.color[0], run.color[1], run.color[2]);
            let font = FontId::new(
                (run.size_pt as f32 * scale).max(1.0),
                run.face.egui_family(),
            );
            let pos = Pos2::new(
                rect.left() + run.x_pt as f32 * scale,
                rect.top() + (line.baseline_pt as f32 - run.size_pt as f32 * 0.82) * scale,
            );
            painter.text(pos, Align2::LEFT_TOP, run.text.clone(), font, color);
        }
    }
    if let Some(cap) = &page.drop_cap {
        let font = FontId::new(
            (cap.size_pt as f32 * scale).max(1.0),
            cap.face.egui_family(),
        );
        painter.text(
            Pos2::new(
                rect.left() + cap.x_pt as f32 * scale,
                rect.top() + cap.top_pt as f32 * scale,
            ),
            Align2::LEFT_TOP,
            cap.text.clone(),
            font,
            Color32::from_rgb(30, 31, 34),
        );
    }
}

fn draw_page_caption(
    painter: egui::Painter,
    origin: Pos2,
    page: &TypesetPage,
    side: &str,
    signature_label: Option<&str>,
) {
    painter.text(
        Pos2::new(origin.x, origin.y - 7.0),
        Align2::LEFT_BOTTOM,
        format!(
            "{} · {} · p.{}",
            side,
            page_label(page),
            page.physical_index
        ),
        FontId::proportional(8.5),
        theme::FAINT,
    );
    if let Some(label) = signature_label.filter(|_| page.signature > 0) {
        painter.text(
            Pos2::new(origin.x, origin.y - 17.0),
            Align2::LEFT_BOTTOM,
            label,
            FontId::proportional(7.5),
            theme::ACCENT,
        );
    }
}

fn page_label(page: &TypesetPage) -> &'static str {
    match page.kind {
        PageKind::HalfTitle => "half-title",
        PageKind::Title => "title",
        PageKind::Copyright => "copyright",
        PageKind::Dedication => "dedication",
        PageKind::ChapterStart => "chapter opening",
        PageKind::Body => "body",
        PageKind::Colophon => "colophon",
        PageKind::Blank => "blank",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_title_updates_the_markdown_heading() {
        let mut chapter = Chapter::new(1, "Old Title");
        chapter.markdown = "## Old Title\n\nBody text.\n".to_string();
        set_chapter_title(&mut chapter, "New Title".to_string());
        assert!(chapter.markdown.starts_with("## New Title\n"));
        refresh_chapter_from_markdown(&mut chapter);
        assert_eq!(chapter.title, "New Title");
    }

    #[test]
    fn even_page_counts_expose_the_final_verso() {
        assert_eq!(max_spread_right(16), 17);
        assert_eq!(max_spread_right(17), 17);
        assert_eq!(max_spread_right(0), 1);
    }

    #[test]
    fn editing_title_adds_a_heading_when_missing() {
        let mut chapter = Chapter::new(1, "Old Title");
        chapter.markdown = "Body only.\n".to_string();
        set_chapter_title(&mut chapter, "New Title".to_string());
        assert!(chapter.markdown.starts_with("# New Title\n\n"));
        assert_eq!(chapter.title, "New Title");
    }
}
