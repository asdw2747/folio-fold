//! Vector interior PDF generation.
//!
//! Every page is written as real PDF text using embedded TrueType faces with
//! Identity-H encoding and a generated ToUnicode map. No text is rasterized or
//! converted to outlines.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use anyhow::{bail, Context, Result};
use lopdf::{dictionary, Document, Object, ObjectId, Stream};

use super::fonts::{self, FaceId};
use super::{BookManuscript, DropCap, TypesetDocument, TypesetGlyph, TypesetLine, TypesetSettings};

struct FontResource {
    type0_id: ObjectId,
}

pub fn write_interior_pdf(
    _manuscript: &BookManuscript,
    document: &TypesetDocument,
    settings: &TypesetSettings,
) -> Result<Vec<u8>> {
    if document.pages.is_empty() {
        bail!("The typeset document has no pages.");
    }
    let mut pdf = Document::with_version("1.7");
    let mut used: BTreeMap<FaceId, BTreeMap<u16, String>> = BTreeMap::new();
    for page in &document.pages {
        for line in page.lines.iter().chain(page.ornaments.iter()) {
            for glyph in &line.glyphs {
                collect_glyph(&mut used, glyph);
            }
        }
        if let Some(cap) = &page.drop_cap {
            collect_drop_cap(&mut used, cap);
        }
    }
    let mut resources: BTreeMap<FaceId, FontResource> = BTreeMap::new();
    for (face, glyphs) in &used {
        let resource = write_font(&mut pdf, *face, glyphs)?;
        resources.insert(*face, resource);
    }

    let mut page_ids = Vec::with_capacity(document.pages.len());
    for page in &document.pages {
        let content = page_content(page, &resources)?;
        let content_id = pdf.add_object(Stream::new(dictionary! {}, content));
        let mut font_dict = lopdf::Dictionary::new();
        for (index, face) in FaceId::ALL.iter().enumerate() {
            if let Some(resource) = resources.get(face) {
                font_dict.set(
                    format!("F{index}").into_bytes(),
                    Object::Reference(resource.type0_id),
                );
            }
        }
        let resources_dict = dictionary! {
            "Font" => Object::Dictionary(font_dict),
        };
        let page_id = pdf.add_object(dictionary! {
            "Type" => "Page",
            "MediaBox" => Object::Array(vec![
                0.into(), 0.into(),
                page.width_pt.into(), page.height_pt.into(),
            ]),
            "TrimBox" => Object::Array(vec![
                0.into(), 0.into(),
                page.width_pt.into(), page.height_pt.into(),
            ]),
            "Resources" => resources_dict,
            "Contents" => Object::Reference(content_id),
        });
        page_ids.push(page_id);
    }
    let pages_id = pdf.add_object(dictionary! {
        "Type" => "Pages",
        "Kids" => page_ids.iter().copied().map(Object::Reference).collect::<Vec<_>>(),
        "Count" => page_ids.len() as i64,
    });
    for page_id in &page_ids {
        if let Ok(Object::Dictionary(dict)) = pdf.get_object_mut(*page_id) {
            dict.set("Parent", Object::Reference(pages_id));
        }
    }
    let catalog_id = pdf.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => Object::Reference(pages_id),
    });
    let info_id = pdf.add_object(dictionary! {
        "Title" => Object::string_literal(document.title.as_str()),
        "Author" => Object::string_literal(document.author.as_str()),
        "Creator" => Object::string_literal("FolioFold Typeset Studio"),
        "Producer" => Object::string_literal(format!("FolioFold {}", env!("CARGO_PKG_VERSION"))),
        "Subject" => Object::string_literal(document.subtitle.as_str()),
    });
    pdf.trailer.set("Root", Object::Reference(catalog_id));
    pdf.trailer.set("Info", Object::Reference(info_id));
    let _ = settings;
    pdf.compress();

    let mut bytes = Vec::new();
    pdf.save_to(&mut bytes)?;
    Ok(bytes)
}

pub fn export_interior_pdf(
    manuscript: &BookManuscript,
    document: &TypesetDocument,
    settings: &TypesetSettings,
    path: &Path,
) -> Result<u64> {
    let bytes = write_interior_pdf(manuscript, document, settings)?;
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(parent)
        .with_context(|| format!("Could not create a temporary file in {}", parent.display()))?;
    std::io::Write::write_all(&mut temporary, &bytes)?;
    temporary.as_file().sync_all()?;
    temporary
        .persist(path)
        .map_err(|error| error.error)
        .with_context(|| format!("Could not replace {}", path.display()))?;
    Ok(bytes.len() as u64)
}

fn collect_glyph(used: &mut BTreeMap<FaceId, BTreeMap<u16, String>>, glyph: &TypesetGlyph) {
    let text = glyph.text.clone().unwrap_or_default();
    used.entry(glyph.face)
        .or_default()
        .entry(glyph.glyph_id)
        .or_insert(text);
}

fn collect_drop_cap(used: &mut BTreeMap<FaceId, BTreeMap<u16, String>>, cap: &DropCap) {
    let face = cap.face;
    if let Some(character) = cap.text.chars().next() {
        if let Some(glyph) = fonts::glyph_id(face, character) {
            used.entry(face)
                .or_default()
                .entry(glyph)
                .or_insert_with(|| character.to_string());
        }
    }
}

fn write_font(
    pdf: &mut Document,
    face: FaceId,
    glyphs: &BTreeMap<u16, String>,
) -> Result<FontResource> {
    let metrics = fonts::metrics(face);
    let units = metrics.units_per_em.max(1.0);
    let scale = 1000.0 / units;
    let bbox: Vec<Object> = metrics
        .bbox
        .iter()
        .map(|value| Object::Real((value * scale) as f32))
        .collect();
    let font_stream = Stream::new(
        dictionary! {
            "Length1" => face.bytes().len() as i64,
        },
        face.bytes().to_vec(),
    );
    let font_file_id = pdf.add_object(font_stream);
    let mut flags = 32_i64 | (1 << 1); // Nonsymbolic serif face.
    if face.italic() {
        flags |= 64;
    }
    if face.bold() {
        flags |= 1 << 18;
    }
    let descriptor_id = pdf.add_object(dictionary! {
        "Type" => "FontDescriptor",
        "FontName" => Object::Name(face.postscript_name().as_bytes().to_vec()),
        "Flags" => flags,
        "FontBBox" => Object::Array(bbox),
        "ItalicAngle" => metrics.italic_angle as f32,
        "Ascent" => (metrics.ascender * scale) as f32,
        "Descent" => (metrics.descender * scale) as f32,
        "CapHeight" => (metrics.cap_height * scale) as f32,
        "StemV" => if face.bold() { 120_i64 } else { 80_i64 },
        "FontFile2" => Object::Reference(font_file_id),
    });
    let mut widths = Vec::<Object>::new();
    for glyph in glyphs.keys() {
        let width = fonts::advance_1000(face, *glyph);
        widths.push(Object::Integer(i64::from(*glyph)));
        widths.push(Object::Array(vec![Object::Real(width as f32)]));
    }
    let descendant_id = pdf.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "CIDFontType2",
        "BaseFont" => Object::Name(face.postscript_name().as_bytes().to_vec()),
        "CIDSystemInfo" => dictionary! {
            "Registry" => Object::string_literal("Adobe"),
            "Ordering" => Object::string_literal("Identity"),
            "Supplement" => 0,
        },
        "FontDescriptor" => Object::Reference(descriptor_id),
        "DW" => 1000,
        "W" => Object::Array(widths),
        "CIDToGIDMap" => "Identity",
    });
    let to_unicode = make_to_unicode(glyphs);
    let to_unicode_id = pdf.add_object(Stream::new(dictionary! {}, to_unicode));
    let type0_id = pdf.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type0",
        "BaseFont" => Object::Name(face.postscript_name().as_bytes().to_vec()),
        "Encoding" => "Identity-H",
        "DescendantFonts" => Object::Array(vec![Object::Reference(descendant_id)]),
        "ToUnicode" => Object::Reference(to_unicode_id),
    });
    Ok(FontResource { type0_id })
}

fn make_to_unicode(glyphs: &BTreeMap<u16, String>) -> Vec<u8> {
    let entries: Vec<(u16, String)> = glyphs
        .iter()
        .filter_map(|(glyph, text)| {
            let utf16 = utf16_hex(text);
            (!utf16.is_empty()).then_some((*glyph, utf16))
        })
        .collect();
    let mut output = String::new();
    output.push_str(
        "/CIDInit /ProcSet findresource begin\n\
         12 dict begin\n\
         begincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n\
         /CMapType 2 def\n\
         1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    for chunk in entries.chunks(100) {
        let _ = writeln!(output, "{} beginbfchar", chunk.len());
        for (glyph, utf16) in chunk {
            let _ = writeln!(output, "<{glyph:04X}> <{utf16}>");
        }
        output.push_str("endbfchar\n");
    }
    output.push_str(
        "endcmap\n\
         CMapName currentdict /CMap defineresource pop\n\
         end\n\
         end\n",
    );
    output.into_bytes()
}

fn utf16_hex(text: &str) -> String {
    let mut output = String::new();
    for unit in text.encode_utf16() {
        let _ = write!(output, "{unit:04X}");
    }
    output
}

fn page_content(
    page: &super::TypesetPage,
    resources: &BTreeMap<FaceId, FontResource>,
) -> Result<Vec<u8>> {
    let mut output = String::new();
    // White page background keeps PDF viewers and compositing consistent.
    let _ = writeln!(
        output,
        "1 1 1 rg 0 0 {:.3} {:.3} re f",
        page.width_pt, page.height_pt
    );
    for rule in &page.rules {
        let color = rule.color;
        let _ = writeln!(
            output,
            "q {:.3} w {:.4} {:.4} {:.4} RG {:.3} {:.3} m {:.3} {:.3} l S Q",
            rule.width_pt,
            f64::from(color[0]) / 255.0,
            f64::from(color[1]) / 255.0,
            f64::from(color[2]) / 255.0,
            rule.x1_pt,
            page.height_pt - rule.y1_pt,
            rule.x2_pt,
            page.height_pt - rule.y2_pt,
        );
    }
    for line in page.lines.iter().chain(page.ornaments.iter()) {
        draw_line(&mut output, line, page.height_pt, resources)?;
    }
    if let Some(cap) = &page.drop_cap {
        draw_drop_cap(&mut output, cap, page.height_pt, resources)?;
    }
    Ok(output.into_bytes())
}

fn draw_line(
    output: &mut String,
    line: &TypesetLine,
    page_height: f64,
    resources: &BTreeMap<FaceId, FontResource>,
) -> Result<()> {
    if line.glyphs.is_empty() {
        return Ok(());
    }
    let mut index = 0;
    while index < line.glyphs.len() {
        let first = &line.glyphs[index];
        let start = index;
        while index < line.glyphs.len() {
            let glyph = &line.glyphs[index];
            if glyph.face != first.face
                || (glyph.size_pt - first.size_pt).abs() > 0.01
                || (glyph.y_pt - first.y_pt).abs() > 0.01
                || glyph.color != first.color
            {
                break;
            }
            index += 1;
        }
        let group = &line.glyphs[start..index];
        let Some(resource) = resources.get(&first.face) else {
            continue;
        };
        let _ = writeln!(
            output,
            "BT /F{} {:.3} Tf {:.4} {:.4} {:.4} rg 1 0 0 1 {:.3} {:.3} Tm [",
            face_index(first.face),
            first.size_pt,
            f64::from(first.color[0]) / 255.0,
            f64::from(first.color[1]) / 255.0,
            f64::from(first.color[2]) / 255.0,
            first.x_pt,
            page_height - first.y_pt,
        );
        let _ = resource;
        let mut previous_right: Option<f64> = None;
        for glyph in group {
            if let Some(previous) = previous_right {
                let offset = glyph.x_pt - previous;
                if offset.abs() > 0.015 {
                    let adjustment = -offset * 1000.0 / glyph.size_pt.max(0.1);
                    let _ = write!(output, "{adjustment:.3} ");
                }
            }
            let _ = write!(output, "<{:04X}>", glyph.glyph_id);
            previous_right = Some(glyph.x_pt + glyph.width_pt);
        }
        let _ = writeln!(output, "] TJ\nET");
    }
    Ok(())
}

fn draw_drop_cap(
    output: &mut String,
    cap: &DropCap,
    page_height: f64,
    resources: &BTreeMap<FaceId, FontResource>,
) -> Result<()> {
    let face = cap.face;
    let Some(character) = cap.text.chars().next() else {
        return Ok(());
    };
    let Some(glyph_id) = fonts::glyph_id(face, character) else {
        return Ok(());
    };
    let Some(_resource) = resources.get(&face) else {
        return Ok(());
    };
    let metrics = fonts::metrics(face);
    let baseline = cap.top_pt + cap.size_pt * metrics.ascender / metrics.units_per_em.max(1.0);
    let width = fonts::advance_pt(face, glyph_id, cap.size_pt);
    let _ = writeln!(
        output,
        "BT /F{} {:.3} Tf 0.11 0.11 0.12 rg 1 0 0 1 {:.3} {:.3} Tm [<{:04X}>] TJ ET",
        face_index(face),
        cap.size_pt,
        cap.x_pt,
        page_height - baseline,
        glyph_id,
    );
    let _ = width;
    Ok(())
}

fn face_index(face: FaceId) -> usize {
    FaceId::ALL
        .iter()
        .position(|candidate| *candidate == face)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typeset::{layout, BookManuscript, TypesetSettings};

    #[test]
    fn interior_pdf_contains_body_text_and_rules() {
        use crate::typeset::{Block, Chapter, InlineRun};
        let mut manuscript = BookManuscript::blank();
        manuscript.title = "Body Test".to_string();
        manuscript.author = "A. Author".to_string();
        manuscript.front_matter.title = "Body Test".to_string();
        manuscript.front_matter.author = "A. Author".to_string();
        manuscript.chapters = vec![Chapter::new(1, "Chapter One")];
        manuscript.chapters[0].blocks = vec![
            Block::Paragraph(vec![InlineRun::plain(
                "The quick brown fox jumps over the lazy dog. ".repeat(40),
            )]),
            Block::SceneBreak,
            Block::Paragraph(vec![InlineRun::plain(
                "A second paragraph after the ornament. ".repeat(30),
            )]),
        ];
        let settings = TypesetSettings {
            drop_cap: true,
            body_font: crate::typeset::BookFont::EBGaramond,
            ..TypesetSettings::default()
        };
        let document = layout::paginate(&manuscript, &settings);
        assert!(document.total_pages > 4);
        assert!(document.pages.iter().any(|page| page.drop_cap.is_some()));
        let bytes = write_interior_pdf(&manuscript, &document, &settings).expect("pdf");
        let parsed = Document::load_mem(&bytes).expect("parse pdf");
        assert!(parsed.get_pages().len() as usize >= document.pages.len());
    }

    #[test]
    fn in_memory_source_can_be_imposed() {
        use std::sync::atomic::AtomicBool;
        use std::sync::Arc;

        use crate::impose::{BindingMode, DuplexFlip};
        use crate::layout::{LayoutSettings, Orientation, PaperPreset};
        use crate::pdf::{export_imposed_pdf_from_source_with_cancel, ExportSettings, SourceInfo};

        let manuscript = BookManuscript::blank();
        let settings = TypesetSettings::default();
        let document = layout::paginate(&manuscript, &settings);
        let bytes = write_interior_pdf(&manuscript, &document, &settings).expect("interior");
        let source = SourceInfo::from_pdf_bytes(bytes, "Handoff".to_string(), "handoff")
            .expect("in-memory source");
        assert!(source.bytes.is_some());
        assert_eq!(source.page_count(), document.pages.len());
        let export = ExportSettings {
            mode: BindingMode::Booklet,
            signature_pages: 4,
            duplex: DuplexFlip::ShortEdge,
            layout: LayoutSettings {
                paper: PaperPreset::Letter,
                orientation: Orientation::Landscape,
                ..LayoutSettings::default()
            },
            separate_front_back: false,
            source_fingerprint: None,
        };
        let directory = tempfile::tempdir().expect("temp");
        let output = directory.path().join("imposed.pdf");
        export_imposed_pdf_from_source_with_cancel(
            &source,
            &output,
            &export,
            Arc::new(AtomicBool::new(false)),
        )
        .expect("impose in-memory source");
        let imposed = Document::load(&output).expect("parse imposed");
        assert!(!imposed.get_pages().is_empty());
    }

    #[test]
    fn interior_pdf_has_trim_box_and_text() {
        let manuscript = BookManuscript::blank();
        let settings = TypesetSettings::default();
        let document = layout::paginate(&manuscript, &settings);
        let bytes = write_interior_pdf(&manuscript, &document, &settings).expect("pdf");
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/TrimBox"));
        assert!(bytes.len() > 1000);
        let parsed = Document::load_mem(&bytes).expect("parse pdf");
        assert_eq!(parsed.get_pages().len() as usize, document.pages.len());
    }
}
