//! Import EPUB, Markdown, and plain-text sources into an editable manuscript.

use std::path::Path;

use anyhow::{bail, Context, Result};
use ego_tree::NodeRef;
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use scraper::{ElementRef, Html, Node};

use super::{Block, BookManuscript, Chapter, ColophonSpec, FrontMatter, InlineRun};

#[derive(Clone, Debug)]
pub struct ImportResult {
    pub manuscript: BookManuscript,
    pub warnings: Vec<String>,
}

pub fn import_path(path: &Path) -> Result<ImportResult> {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("epub") => import_epub(path),
        Some("md" | "markdown" | "mdown" | "mkd") => {
            let text = std::fs::read_to_string(path)
                .with_context(|| format!("Could not read {}", path.display()))?;
            Ok(import_markdown(&text, stem(path)))
        }
        Some("txt" | "text") => {
            let text = std::fs::read_to_string(path)
                .with_context(|| format!("Could not read {}", path.display()))?;
            Ok(import_text(&text, stem(path)))
        }
        _ => bail!(
            "{} is not a supported manuscript. Choose EPUB, Markdown, or plain text.",
            path.display()
        ),
    }
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| "Untitled Book".to_string())
}

pub fn import_epub(path: &Path) -> Result<ImportResult> {
    let mut doc = epub::doc::EpubDoc::new(path)
        .with_context(|| format!("Could not open EPUB {}", path.display()))?;
    let title = doc
        .get_title()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| stem(path));
    let author = doc
        .mdata("creator")
        .map(|item| item.value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_default();
    let language = doc
        .mdata("language")
        .map(|item| item.value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "en".to_string());
    let publisher = doc
        .mdata("publisher")
        .map(|item| item.value.trim().to_string())
        .unwrap_or_default();
    let date = doc
        .mdata("date")
        .map(|item| item.value.trim().to_string())
        .unwrap_or_default();

    let spine_len = doc.get_num_chapters();
    let mut chapters = Vec::new();
    let mut warnings = Vec::new();
    let mut id = 1_u64;
    for index in 0..spine_len {
        if !doc.set_current_chapter(index) {
            continue;
        }
        let Some((html, _mime)) = doc.get_current_str() else {
            continue;
        };
        if html.trim().is_empty() {
            continue;
        }
        let (heading, blocks) = parse_xhtml(&html);
        if blocks.is_empty() {
            continue;
        }
        let title = heading
            .filter(|text| !text.trim().is_empty())
            .unwrap_or_else(|| format!("Chapter {}", chapters.len() + 1));
        let mut chapter = Chapter::new(id, title);
        chapter.blocks = blocks;
        chapter.markdown = blocks_to_markdown(&chapter.blocks);
        chapters.push(chapter);
        id += 1;
    }
    if chapters.is_empty() {
        bail!(
            "{} has no readable XHTML chapters in its spine.",
            path.display()
        );
    }
    if !language.eq_ignore_ascii_case("en") {
        warnings.push(format!(
            "EPUB language is {language}; line breaking uses embedded en-us hyphenation."
        ));
    }

    let mut manuscript = BookManuscript {
        title: title.clone(),
        subtitle: String::new(),
        author: author.clone(),
        imprint: publisher.clone(),
        chapters,
        front_matter: FrontMatter::default(),
        colophon: ColophonSpec::default(),
    };
    manuscript.front_matter.title = title;
    manuscript.front_matter.author = author;
    manuscript.front_matter.source_credit = if publisher.is_empty() {
        format!("Source EPUB: {}", path.display())
    } else {
        format!("{publisher} · EPUB edition")
    };
    manuscript.front_matter.imprint = publisher;
    manuscript.front_matter.imprint_year = date.chars().take(4).collect();
    manuscript.front_matter.source_author = manuscript.author.clone();
    Ok(ImportResult {
        manuscript,
        warnings,
    })
}

fn parse_xhtml(html: &str) -> (Option<String>, Vec<Block>) {
    let document = Html::parse_fragment(html);
    let body = document
        .select(&scraper::Selector::parse("body").expect("body selector"))
        .next()
        .unwrap_or_else(|| document.root_element());
    let mut blocks = Vec::new();
    let mut first_heading = None;
    for child in body.children() {
        collect_epub_block(child, &mut blocks, &mut first_heading, false, false, 0);
    }
    (first_heading, blocks)
}

fn collect_epub_block(
    node: NodeRef<'_, Node>,
    blocks: &mut Vec<Block>,
    first_heading: &mut Option<String>,
    mut italic: bool,
    mut bold: bool,
    depth: usize,
) {
    if depth > 48 {
        return;
    }
    match node.value() {
        Node::Text(text) => {
            let normalized = normalize_inline(text.text.as_ref());
            if !normalized.is_empty() && blocks.is_empty() {
                let runs = normalize_run_spacing(vec![InlineRun {
                    text: normalized,
                    italic,
                    bold,
                }]);
                if !runs.is_empty() {
                    blocks.push(Block::Paragraph(runs));
                }
            }
        }
        Node::Element(_) => {
            let Some(element) = ElementRef::wrap(node) else {
                return;
            };
            let name = element.value().name();
            match name {
                "script" | "style" | "nav" | "svg" | "img" | "image" => {}
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    let runs = collect_inline(element, italic, bold);
                    let text = runs_text(&runs);
                    if text.trim().is_empty() {
                        return;
                    }
                    let level = name[1..].parse::<u8>().unwrap_or(1);
                    if first_heading.is_none() && level <= 3 {
                        *first_heading = Some(text);
                    } else {
                        blocks.push(Block::Heading { level, runs });
                    }
                }
                "p" => {
                    let runs = collect_inline(element, italic, bold);
                    let text = runs_text(&runs);
                    if text.trim().is_empty() {
                        return;
                    }
                    if is_scene_break(&text) {
                        blocks.push(Block::SceneBreak);
                    } else {
                        blocks.push(Block::Paragraph(runs));
                    }
                }
                "hr" => blocks.push(Block::SceneBreak),
                "blockquote" => {
                    let runs = collect_inline(element, italic, bold);
                    let text = runs_text(&runs);
                    if !text.trim().is_empty() {
                        blocks.push(Block::BlockQuote(runs));
                    }
                }
                "ul" | "ol" => {
                    for item in element.children().filter_map(ElementRef::wrap) {
                        if item.value().name() != "li" {
                            continue;
                        }
                        let mut runs = collect_inline(item, italic, bold);
                        if runs.is_empty() {
                            continue;
                        }
                        runs.insert(0, InlineRun::plain("• "));
                        blocks.push(Block::Paragraph(runs));
                    }
                }
                "em" | "i" | "cite" => {
                    italic = true;
                    for child in element.children() {
                        collect_epub_block(child, blocks, first_heading, italic, bold, depth + 1);
                    }
                }
                "strong" | "b" => {
                    bold = true;
                    for child in element.children() {
                        collect_epub_block(child, blocks, first_heading, italic, bold, depth + 1);
                    }
                }
                "br" => {}
                _ => {
                    // Containers such as body, div, section, article, and main.
                    // Only descend if they actually contain block-level content;
                    // otherwise a loose text node would be duplicated.
                    let has_block_children = element.children().any(|child| {
                        ElementRef::wrap(child)
                            .is_some_and(|child| is_block_element(child.value().name()))
                    });
                    if has_block_children {
                        for child in element.children() {
                            collect_epub_block(
                                child,
                                blocks,
                                first_heading,
                                italic,
                                bold,
                                depth + 1,
                            );
                        }
                    } else {
                        let runs = collect_inline(element, italic, bold);
                        let text = runs_text(&runs);
                        if !text.trim().is_empty() {
                            blocks.push(Block::Paragraph(runs));
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

fn is_block_element(name: &str) -> bool {
    matches!(
        name,
        "p" | "div"
            | "section"
            | "article"
            | "main"
            | "blockquote"
            | "ul"
            | "ol"
            | "hr"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
    )
}

fn collect_inline(element: ElementRef<'_>, italic: bool, bold: bool) -> Vec<InlineRun> {
    let mut runs = Vec::new();
    collect_inline_children(element, italic, bold, &mut runs, 0);
    normalize_run_spacing(runs)
}

fn collect_inline_children(
    element: ElementRef<'_>,
    italic: bool,
    bold: bool,
    runs: &mut Vec<InlineRun>,
    depth: usize,
) {
    if depth > 48 {
        return;
    }
    for child in element.children() {
        match child.value() {
            Node::Text(text) => {
                let normalized = normalize_inline(text);
                if !normalized.is_empty() {
                    runs.push(InlineRun {
                        text: normalized,
                        italic,
                        bold,
                    });
                }
            }
            Node::Element(_) => {
                let Some(child_element) = ElementRef::wrap(child) else {
                    continue;
                };
                let name = child_element.value().name();
                let child_italic = italic || matches!(name, "em" | "i" | "cite");
                let child_bold = bold || matches!(name, "strong" | "b");
                match name {
                    "script" | "style" | "svg" | "img" | "image" => {}
                    "br" => runs.push(InlineRun::plain(" ")),
                    _ => collect_inline_children(
                        child_element,
                        child_italic,
                        child_bold,
                        runs,
                        depth + 1,
                    ),
                }
            }
            _ => {}
        }
    }
}

/// Collapse internal whitespace while preserving the presence of leading and
/// trailing whitespace. Inline nodes rely on those edge spaces to keep
/// `stood <em>The Nightcap</em>` from becoming `stood*The Nightcap*`.
fn normalize_inline(text: &str) -> String {
    let leading = text.chars().next().is_some_and(char::is_whitespace);
    let trailing = text.chars().last().is_some_and(char::is_whitespace);
    let core = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if core.is_empty() {
        if leading || trailing {
            " ".to_string()
        } else {
            String::new()
        }
    } else {
        let mut output = String::with_capacity(core.len() + 2);
        if leading {
            output.push(' ');
        }
        output.push_str(&core);
        if trailing {
            output.push(' ');
        }
        output
    }
}

/// Move spaces at the edges of styled runs into plain runs, collapse duplicate
/// boundary spaces, and trim the paragraph's outer whitespace.
fn normalize_run_spacing(runs: Vec<InlineRun>) -> Vec<InlineRun> {
    let mut expanded = Vec::new();
    for run in runs {
        if run.text.is_empty() {
            continue;
        }
        let leading = run.text.chars().next().is_some_and(char::is_whitespace);
        let trailing = run.text.chars().last().is_some_and(char::is_whitespace);
        let core = run.text.trim_matches(char::is_whitespace);
        if leading {
            expanded.push(InlineRun::plain(" "));
        }
        if !core.is_empty() {
            expanded.push(InlineRun {
                text: core.to_string(),
                italic: run.italic,
                bold: run.bold,
            });
        }
        if trailing {
            expanded.push(InlineRun::plain(" "));
        }
    }

    let mut merged = merge_runs(expanded);
    for run in &mut merged {
        run.text = collapse_spaces(&run.text);
    }
    let mut output: Vec<InlineRun> = Vec::new();
    for mut run in merged.drain(..) {
        if let Some(previous) = output.last_mut() {
            if previous.text.ends_with(' ') && run.text.starts_with(' ') {
                run.text.remove(0);
            }
        }
        if !run.text.is_empty() {
            output.push(run);
        }
    }
    while let Some(first) = output.first_mut() {
        first.text = first.text.trim_start_matches(' ').to_string();
        if first.text.is_empty() {
            output.remove(0);
        } else {
            break;
        }
    }
    while let Some(last) = output.last_mut() {
        last.text = last.text.trim_end_matches(' ').to_string();
        if last.text.is_empty() {
            output.pop();
        } else {
            break;
        }
    }
    output
}

fn collapse_spaces(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut previous_space = false;
    for character in text.chars() {
        if character.is_whitespace() {
            if !previous_space {
                output.push(' ');
                previous_space = true;
            }
        } else {
            output.push(character);
            previous_space = false;
        }
    }
    output
}

fn merge_runs(runs: Vec<InlineRun>) -> Vec<InlineRun> {
    let mut merged: Vec<InlineRun> = Vec::new();
    for run in runs {
        if run.text.is_empty() {
            continue;
        }
        if let Some(previous) = merged.last_mut() {
            if previous.italic == run.italic && previous.bold == run.bold {
                previous.text.push_str(&run.text);
                continue;
            }
        }
        merged.push(run);
    }
    merged
}

fn runs_text(runs: &[InlineRun]) -> String {
    runs.iter().map(|run| run.text.as_str()).collect()
}

fn is_scene_break(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.len() > 24 {
        return false;
    }
    let stripped: String = trimmed
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();
    !stripped.is_empty()
        && stripped
            .chars()
            .all(|character| matches!(character, '*' | '-' | '—' | '~' | '❦' | '•' | '·' | '⁂'))
}

pub fn import_markdown(text: &str, fallback_title: String) -> ImportResult {
    let (book_title, body) =
        markdown_book_title(text).unwrap_or((fallback_title.clone(), text.to_string()));
    let chunks = split_markdown_chapters(&body);
    let mut chapters = Vec::new();
    for (index, (title, chunk)) in chunks.into_iter().enumerate() {
        let title = title.unwrap_or_else(|| {
            if index == 0 {
                book_title.clone()
            } else {
                format!("Chapter {}", index + 1)
            }
        });
        let blocks = chapter_blocks(&chunk, &title);
        if blocks.is_empty() {
            continue;
        }
        let mut chapter = Chapter::new(index as u64 + 1, title);
        chapter.blocks = blocks;
        chapter.markdown = chunk;
        chapters.push(chapter);
    }
    if chapters.is_empty() {
        let mut chapter = Chapter::new(1, book_title.clone());
        chapter.blocks = markdown_blocks(&body);
        chapter.markdown = body;
        chapters.push(chapter);
    }
    let mut manuscript = BookManuscript {
        title: book_title.clone(),
        subtitle: String::new(),
        author: String::new(),
        imprint: String::new(),
        chapters,
        front_matter: FrontMatter::default(),
        colophon: ColophonSpec::default(),
    };
    manuscript.front_matter.title = book_title;
    ImportResult {
        manuscript,
        warnings: Vec::new(),
    }
}

/// When a Markdown file opens with a single H1 followed by H2 chapter
/// headings, treat that H1 as the book title rather than a chapter.
fn markdown_book_title(text: &str) -> Option<(String, String)> {
    let mut lines = text.lines();
    let first = lines.next()?;
    let title = first.strip_prefix("# ")?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let rest: Vec<&str> = lines.collect();
    if rest
        .iter()
        .filter(|line| line.trim_start().starts_with("## "))
        .count()
        >= 1
        && !rest.iter().any(|line| line.trim_start().starts_with("# "))
    {
        let mut body = rest.join("\n");
        body.push('\n');
        Some((title, body))
    } else {
        None
    }
}

/// Split at top-level ATX headings, ignoring fenced code blocks.
fn split_markdown_chapters(text: &str) -> Vec<(Option<String>, String)> {
    let mut chunks: Vec<(Option<String>, String)> = Vec::new();
    let mut current = String::new();
    let mut current_title: Option<String> = None;
    let mut in_fence = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
        }
        let is_chapter_heading = !in_fence
            && (line.starts_with("# ") || line.starts_with("## "))
            && !line.starts_with("### ");
        if is_chapter_heading {
            if !current.trim().is_empty() {
                chunks.push((current_title.take(), std::mem::take(&mut current)));
            } else {
                current.clear();
            }
            let title = line.trim_start_matches('#').trim().to_string();
            current_title = Some(title);
            current.push_str(line);
            current.push('\n');
        } else {
            current.push_str(line);
            current.push('\n');
        }
    }
    if !current.trim().is_empty() {
        chunks.push((current_title, current));
    }
    chunks
}

/// Parse a chapter body and drop a leading heading that merely repeats the
/// chapter title displayed by the typesetter.
pub fn chapter_blocks(text: &str, title: &str) -> Vec<Block> {
    let mut blocks = markdown_blocks(text);
    if let Some(Block::Heading { level, runs }) = blocks.first() {
        if *level <= 2 && runs_text(runs).trim() == title.trim() {
            blocks.remove(0);
        }
    }
    blocks
}

pub fn markdown_blocks(text: &str) -> Vec<Block> {
    let mut parser = Parser::new_ext(text, Options::all());
    let mut blocks: Vec<Block> = Vec::new();
    let mut runs: Vec<InlineRun> = Vec::new();
    let mut italic_depth = 0_u32;
    let mut bold_depth = 0_u32;
    let mut blockquote_depth = 0_u32;
    let mut heading_level: Option<u8> = None;
    let mut list_item_depth = 0_u32;
    let mut in_code_block = false;

    for event in parser.by_ref() {
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {
                    runs.clear();
                    if list_item_depth > 0 {
                        runs.push(InlineRun::plain("• "));
                    }
                }
                Tag::Heading { level, .. } => {
                    runs.clear();
                    heading_level = Some(heading_level_number(level));
                }
                Tag::BlockQuote(_) => {
                    blockquote_depth += 1;
                }
                Tag::Emphasis => italic_depth += 1,
                Tag::Strong => bold_depth += 1,
                Tag::List(_) => {}
                Tag::Item => {
                    list_item_depth += 1;
                    runs.clear();
                }
                Tag::CodeBlock(_) => {
                    in_code_block = true;
                }
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph => {
                    flush_markdown_block(
                        &mut blocks,
                        &mut runs,
                        heading_level,
                        blockquote_depth,
                        list_item_depth,
                    );
                    runs.clear();
                }
                TagEnd::Heading(_) => {
                    flush_markdown_block(
                        &mut blocks,
                        &mut runs,
                        heading_level,
                        blockquote_depth,
                        list_item_depth,
                    );
                    runs.clear();
                    heading_level = None;
                }
                TagEnd::BlockQuote(_) => {
                    blockquote_depth = blockquote_depth.saturating_sub(1);
                }
                TagEnd::Emphasis => italic_depth = italic_depth.saturating_sub(1),
                TagEnd::Strong => bold_depth = bold_depth.saturating_sub(1),
                TagEnd::Item => {
                    flush_markdown_block(
                        &mut blocks,
                        &mut runs,
                        heading_level,
                        blockquote_depth,
                        list_item_depth,
                    );
                    runs.clear();
                    list_item_depth = list_item_depth.saturating_sub(1);
                }
                TagEnd::CodeBlock => {
                    flush_markdown_block(
                        &mut blocks,
                        &mut runs,
                        heading_level,
                        blockquote_depth,
                        list_item_depth,
                    );
                    runs.clear();
                    in_code_block = false;
                }
                _ => {}
            },
            Event::Text(text) => {
                let text = if in_code_block {
                    text.to_string()
                } else {
                    normalize_inline(&text)
                };
                if !text.is_empty() {
                    runs.push(InlineRun {
                        text,
                        italic: italic_depth > 0,
                        bold: bold_depth > 0,
                    });
                }
            }
            Event::Code(code) => runs.push(InlineRun {
                text: code.to_string(),
                italic: false,
                bold: false,
            }),
            Event::SoftBreak | Event::HardBreak => runs.push(InlineRun::plain(" ")),
            Event::Rule => {
                flush_markdown_block(
                    &mut blocks,
                    &mut runs,
                    heading_level,
                    blockquote_depth,
                    list_item_depth,
                );
                blocks.push(Block::SceneBreak);
            }
            Event::Html(_) | Event::InlineHtml(_) => {}
            _ => {}
        }
    }
    flush_markdown_block(
        &mut blocks,
        &mut runs,
        heading_level,
        blockquote_depth,
        list_item_depth,
    );
    blocks
}

fn heading_level_number(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn flush_markdown_block(
    blocks: &mut Vec<Block>,
    runs: &mut Vec<InlineRun>,
    heading_level: Option<u8>,
    blockquote_depth: u32,
    list_item_depth: u32,
) {
    let mut merged = merge_runs(std::mem::take(runs));
    if list_item_depth > 0 && !merged.iter().any(|run| run.text.starts_with("• ")) {
        merged.insert(0, InlineRun::plain("• "));
    }
    let merged = normalize_run_spacing(merged);
    let text = runs_text(&merged);
    if text.trim().is_empty() {
        return;
    }
    if heading_level.is_none() && list_item_depth == 0 && is_scene_break(&text) {
        blocks.push(Block::SceneBreak);
        return;
    }
    if let Some(level) = heading_level {
        blocks.push(Block::Heading {
            level,
            runs: merged,
        });
    } else if blockquote_depth > 0 {
        blocks.push(Block::BlockQuote(merged));
    } else {
        blocks.push(Block::Paragraph(merged));
    }
}

pub fn import_text(text: &str, fallback_title: String) -> ImportResult {
    let mut chapters: Vec<Chapter> = Vec::new();
    let mut current_title: Option<String> = None;
    let mut current_blocks: Vec<Block> = Vec::new();
    let mut warnings = Vec::new();
    let mut id = 1_u64;

    for paragraph in split_blank_paragraphs(text) {
        let trimmed = paragraph.trim();
        if trimmed.is_empty() {
            continue;
        }
        let single_line = !trimmed.contains('\n');
        if single_line && is_scene_break(trimmed) {
            current_blocks.push(Block::SceneBreak);
            continue;
        }
        if single_line && looks_like_chapter_heading(trimmed) {
            if !current_blocks.is_empty() {
                chapters.push(finish_text_chapter(
                    id,
                    current_title.take(),
                    std::mem::take(&mut current_blocks),
                    &fallback_title,
                ));
                id += 1;
            }
            current_title = Some(trimmed.to_string());
            continue;
        }
        if single_line && looks_like_all_caps_heading(trimmed) {
            current_blocks.push(Block::Heading {
                level: 2,
                runs: vec![InlineRun::plain(trimmed.to_string())],
            });
            continue;
        }
        let text = trimmed
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        current_blocks.push(Block::plain_paragraph(text));
    }
    if !current_blocks.is_empty() {
        chapters.push(finish_text_chapter(
            id,
            current_title.take(),
            current_blocks,
            &fallback_title,
        ));
    }
    if chapters.is_empty() {
        chapters.push(finish_text_chapter(
            1,
            None,
            vec![Block::plain_paragraph(text.trim())],
            &fallback_title,
        ));
    }
    if chapters.len() == 1 && chapters[0].title == fallback_title {
        warnings.push(
            "No chapter headings were detected; the whole file was imported as one chapter."
                .to_string(),
        );
    }
    let mut manuscript = BookManuscript {
        title: fallback_title.clone(),
        subtitle: String::new(),
        author: String::new(),
        imprint: String::new(),
        chapters,
        front_matter: FrontMatter::default(),
        colophon: ColophonSpec::default(),
    };
    manuscript.front_matter.title = fallback_title;
    ImportResult {
        manuscript,
        warnings,
    }
}

fn finish_text_chapter(
    id: u64,
    title: Option<String>,
    blocks: Vec<Block>,
    fallback_title: &str,
) -> Chapter {
    let title = title.unwrap_or_else(|| fallback_title.to_string());
    let mut chapter = Chapter::new(id, title);
    chapter.blocks = blocks;
    chapter.markdown = blocks_to_markdown(&chapter.blocks);
    chapter
}

fn split_blank_paragraphs(text: &str) -> Vec<String> {
    let mut paragraphs = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !current.trim().is_empty() {
                paragraphs.push(std::mem::take(&mut current));
            }
        } else {
            if !current.is_empty() {
                current.push('\n');
            }
            current.push_str(line);
        }
    }
    if !current.trim().is_empty() {
        paragraphs.push(current);
    }
    paragraphs
}

fn looks_like_chapter_heading(text: &str) -> bool {
    if text.len() > 90 || text.ends_with(['.', ',', ';', ':']) {
        return false;
    }
    let lower = text.to_ascii_lowercase();
    let prefixes = [
        "chapter",
        "prologue",
        "epilogue",
        "part",
        "book",
        "interlude",
        "afterword",
        "foreword",
        "preface",
        "appendix",
    ];
    prefixes.iter().any(|prefix| lower.starts_with(prefix)) || is_roman_numeral_heading(text)
}

fn is_roman_numeral_heading(text: &str) -> bool {
    let trimmed = text.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 12
        && trimmed
            .chars()
            .all(|character| matches!(character, 'I' | 'V' | 'X' | 'L' | 'C' | 'D' | 'M'))
}

fn looks_like_all_caps_heading(text: &str) -> bool {
    if text.len() > 70 || text.chars().filter(|c| c.is_alphabetic()).count() < 3 {
        return false;
    }
    let letters: Vec<char> = text
        .chars()
        .filter(|character| character.is_alphabetic())
        .collect();
    letters
        .iter()
        .filter(|character| character.is_uppercase())
        .count()
        * 4
        >= letters.len() * 3
}

pub fn blocks_to_markdown(blocks: &[Block]) -> String {
    let mut output = String::new();
    for block in blocks {
        match block {
            Block::Paragraph(runs) => {
                output.push_str(&runs_to_markdown(runs));
                output.push_str("\n\n");
            }
            Block::Heading { level, runs } => {
                output.push_str(&"#".repeat((*level).clamp(1, 6) as usize));
                output.push(' ');
                output.push_str(&runs_to_markdown(runs));
                output.push_str("\n\n");
            }
            Block::BlockQuote(runs) => {
                for line in runs_to_markdown(runs).lines() {
                    output.push_str("> ");
                    output.push_str(line);
                    output.push('\n');
                }
                output.push('\n');
            }
            Block::SceneBreak | Block::HorizontalRule => output.push_str("***\n\n"),
        }
    }
    output
}

fn runs_to_markdown(runs: &[InlineRun]) -> String {
    let mut output = String::new();
    for run in normalize_run_spacing(runs.to_vec()) {
        let mut text = run.text.replace('*', "\\*");
        if run.bold && run.italic {
            text = format!("***{text}***");
        } else if run.bold {
            text = format!("**{text}**");
        } else if run.italic {
            text = format!("*{text}*");
        }
        output.push_str(&text);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_splits_and_preserves_inline_style() {
        let markdown = "# One\n\nHello *world* and **friends**.\n\n***\n\nSecond paragraph.\n\n## Two\n\nLast.\n";
        let result = import_markdown(markdown, "Book".to_string());
        assert_eq!(result.manuscript.chapters.len(), 2);
        assert_eq!(result.manuscript.chapters[0].title, "One");
        assert_eq!(result.manuscript.chapters[1].title, "Two");
        assert!(result.manuscript.chapters[0]
            .blocks
            .iter()
            .any(|block| matches!(block, Block::SceneBreak)));
    }

    #[test]
    fn markdown_uses_leading_h1_as_book_title() {
        let markdown = "# The Lantern\n\n## Chapter One\n\nText.\n\n## Chapter Two\n\nMore.\n";
        let result = import_markdown(markdown, "sample".to_string());
        assert_eq!(result.manuscript.title, "The Lantern");
        assert_eq!(result.manuscript.chapters.len(), 2);
        assert_eq!(result.manuscript.chapters[0].title, "Chapter One");
        assert!(!result.manuscript.chapters[0]
            .blocks
            .iter()
            .any(|block| matches!(block, Block::Heading { .. })));
    }

    #[test]
    fn epub_inline_emphasis_keeps_boundary_spaces() {
        let html = r#"<html><body><p>She stood <em>The Nightcap</em> on the table.</p><p>She stood <em> The Nightcap</em> on the table.</p><p><em>Leading</em> and <strong>bold</strong> text.</p></body></html>"#;
        let (_, blocks) = parse_xhtml(html);
        let markdown = blocks_to_markdown(&blocks);
        assert!(markdown.contains("She stood *The Nightcap* on the table."));
        assert!(!markdown.contains("stood*The Nightcap*"));
        assert!(markdown.contains("*Leading* and **bold** text."));
        assert!(!markdown.contains("stood  *The Nightcap*"));
    }

    #[test]
    fn markdown_import_keeps_spaces_around_emphasis() {
        let result = import_markdown("Hello *world* and **friends**.", "Book".to_string());
        let text = match &result.manuscript.chapters[0].blocks[0] {
            Block::Paragraph(runs) => runs_text(runs),
            other => panic!("expected paragraph, got {other:?}"),
        };
        assert_eq!(text, "Hello world and friends.");
    }

    #[test]
    fn plain_text_detects_common_headings() {
        let text =
            "Chapter One\n\nFirst paragraph.\n\n***\n\nSecond paragraph.\n\nPROLOGUE\n\nOpening.\n";
        let result = import_text(text, "Book".to_string());
        assert_eq!(result.manuscript.chapters.len(), 2);
        assert_eq!(result.manuscript.chapters[0].title, "Chapter One");
    }
}
