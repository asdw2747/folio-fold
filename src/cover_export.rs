//! Print-ready cover exports: tiled cutting templates, full-size raster PDFs,
//! and 300 DPI PNGs with a physical-resolution `pHYs` chunk.

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{bail, Context, Result};
use lopdf::{dictionary, Dictionary, Document, Object, Stream};

use crate::cover_art::{render_cover_raster, CoverArtwork, RasterImage};
use crate::cover_calc::{
    mm_to_pt, CoverGeometry, CoverSettings, CoverStyle, LineMm, PointMm, PrintSheet, RectMm,
    DPI_300, PX_PER_METER_300_DPI,
};
use crate::cover_marks::{
    mark_segments_with_margins, MarkMargins, MarkSegment, MARK_COLOR_RGB, MARK_MARGIN_MM,
    MARK_STROKE_PT,
};
use crate::layout::PT_PER_MM;

const MAX_TEMPLATE_PAGES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverExportKind {
    TemplatePdf,
    PrintPdf,
    Png300,
}

impl CoverExportKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::TemplatePdf => "Cutting & Scoring Template PDF",
            Self::PrintPdf => "Print-Ready Cover PDF",
            Self::Png300 => "300 DPI Cover PNG",
        }
    }

    pub const fn extension(self) -> &'static str {
        match self {
            Self::TemplatePdf | Self::PrintPdf => "pdf",
            Self::Png300 => "png",
        }
    }
}

#[derive(Clone, Debug)]
pub struct CoverExportReport {
    pub path: PathBuf,
    pub kind: CoverExportKind,
    pub pages: usize,
    pub width_mm: f64,
    pub height_mm: f64,
    pub pixel_size: Option<(u32, u32)>,
    pub bytes: u64,
    pub duration_ms: u128,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrintPageLayout {
    pub page_width_mm: f64,
    pub page_height_mm: f64,
    pub cover_x_mm: f64,
    pub cover_y_mm: f64,
    pub rotated_90: bool,
}

impl PrintPageLayout {
    pub fn is_sheet(&self, settings: &CoverSettings) -> bool {
        settings.print_sheet != PrintSheet::CoverSize
    }

    /// Available white margin around the full cover on each local cover edge,
    /// after centering and accounting for 90-degree sheet rotation.
    pub fn cover_margins_mm(&self, geometry: &CoverGeometry) -> MarkMargins {
        let (used_width, used_height) = if self.rotated_90 {
            (geometry.full_height_mm, geometry.full_width_mm)
        } else {
            (geometry.full_width_mm, geometry.full_height_mm)
        };
        let page_left = self.cover_x_mm.max(0.0);
        let page_top = self.cover_y_mm.max(0.0);
        let page_right = (self.page_width_mm - self.cover_x_mm - used_width).max(0.0);
        let page_bottom = (self.page_height_mm - self.cover_y_mm - used_height).max(0.0);
        if self.rotated_90 {
            MarkMargins::new(page_right, page_bottom, page_left, page_top)
        } else {
            MarkMargins::new(page_top, page_right, page_bottom, page_left)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TemplateTile {
    pub index: usize,
    pub column: usize,
    pub row: usize,
    pub columns: usize,
    pub rows: usize,
    pub offset_x_mm: f64,
    pub offset_y_mm: f64,
    pub content_width_mm: f64,
    pub content_height_mm: f64,
}

pub fn tile_layout(
    full_width_mm: f64,
    full_height_mm: f64,
    sheet_width_mm: f64,
    sheet_height_mm: f64,
    margin_mm: f64,
    overlap_mm: f64,
) -> Result<Vec<TemplateTile>> {
    if !full_width_mm.is_finite()
        || !full_height_mm.is_finite()
        || full_width_mm <= 0.0
        || full_height_mm <= 0.0
    {
        bail!("The cover size must be positive.");
    }
    if !sheet_width_mm.is_finite()
        || !sheet_height_mm.is_finite()
        || sheet_width_mm <= 0.0
        || sheet_height_mm <= 0.0
    {
        bail!("The template sheet size must be positive.");
    }
    if !margin_mm.is_finite() || margin_mm < 0.0 {
        bail!("The template margin must be a non-negative finite number.");
    }
    if !overlap_mm.is_finite() {
        bail!("The template overlap must be a finite number.");
    }
    let printable_width = sheet_width_mm - margin_mm * 2.0;
    let printable_height = sheet_height_mm - margin_mm * 2.0;
    if printable_width <= 10.0 || printable_height <= 10.0 {
        bail!("The template margin leaves no printable area.");
    }
    if overlap_mm < 0.0 || overlap_mm >= printable_width || overlap_mm >= printable_height {
        bail!("The template overlap must be non-negative and smaller than the printable area.");
    }
    let columns = tile_count(full_width_mm, printable_width, overlap_mm);
    let rows = tile_count(full_height_mm, printable_height, overlap_mm);
    let page_count = columns.saturating_mul(rows);
    if page_count > MAX_TEMPLATE_PAGES {
        bail!(
            "The cover would require {page_count} template pages; the limit is {MAX_TEMPLATE_PAGES}. \
             Reduce the cover size or use a larger template sheet."
        );
    }
    let mut tiles = Vec::with_capacity(page_count);
    for row in 0..rows {
        for column in 0..columns {
            let offset_x = column as f64 * (printable_width - overlap_mm);
            let offset_y = row as f64 * (printable_height - overlap_mm);
            tiles.push(TemplateTile {
                index: tiles.len() + 1,
                column: column + 1,
                row: row + 1,
                columns,
                rows,
                offset_x_mm: offset_x,
                offset_y_mm: offset_y,
                content_width_mm: printable_width,
                content_height_mm: printable_height,
            });
        }
    }
    Ok(tiles)
}

fn tile_count(total: f64, printable: f64, overlap: f64) -> usize {
    if total <= printable + 0.01 {
        1
    } else {
        ((total - printable) / (printable - overlap)).ceil() as usize + 1
    }
}

pub fn template_page_count(geometry: &CoverGeometry, settings: &CoverSettings) -> Result<usize> {
    let (sheet_width, sheet_height) = settings.template_sheet.size_mm();
    tile_layout(
        geometry.full_width_mm,
        geometry.full_height_mm,
        sheet_width,
        sheet_height,
        settings.template_margin_mm,
        settings.template_overlap_mm,
    )
    .map(|tiles| tiles.len())
}

pub fn export_template_pdf(
    geometry: &CoverGeometry,
    settings: &CoverSettings,
    path: &Path,
) -> Result<CoverExportReport> {
    let started = Instant::now();
    let (sheet_width_mm, sheet_height_mm) = settings.template_sheet.size_mm();
    let tiles = tile_layout(
        geometry.full_width_mm,
        geometry.full_height_mm,
        sheet_width_mm,
        sheet_height_mm,
        settings.template_margin_mm,
        settings.template_overlap_mm,
    )?;
    let mut document = Document::with_version("1.4");
    let font_id = document.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let pages_id = document.new_object_id();
    let mut kids = Vec::with_capacity(tiles.len());

    for tile in &tiles {
        let content = template_page_content(
            geometry,
            settings,
            tile,
            tiles.len(),
            sheet_width_mm,
            sheet_height_mm,
        );
        let mut stream = Stream::new(Dictionary::new(), content.into_bytes());
        stream.compress()?;
        let content_id = document.add_object(Object::Stream(stream));
        let page_id = document.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => Object::Reference(pages_id),
            "MediaBox" => object_array(&[
                0.0,
                0.0,
                mm_to_pt(sheet_width_mm),
                mm_to_pt(sheet_height_mm),
            ]),
            "Resources" => dictionary! {
                "Font" => dictionary! {
                    "F1" => Object::Reference(font_id),
                },
            },
            "Contents" => Object::Reference(content_id),
        });
        kids.push(Object::Reference(page_id));
    }

    finish_document(
        &mut document,
        pages_id,
        kids,
        &format!(
            "{} - FolioFold cover cutting and scoring template",
            geometry.style.short_label()
        ),
    );
    let bytes = save_document(document, path)?;
    Ok(CoverExportReport {
        path: path.to_path_buf(),
        kind: CoverExportKind::TemplatePdf,
        pages: tiles.len(),
        width_mm: geometry.full_width_mm,
        height_mm: geometry.full_height_mm,
        pixel_size: None,
        bytes,
        duration_ms: started.elapsed().as_millis(),
    })
}

pub fn export_print_pdf(
    geometry: &CoverGeometry,
    artwork: &CoverArtwork,
    settings: &CoverSettings,
    path: &Path,
) -> Result<CoverExportReport> {
    let started = Instant::now();
    let layout = print_page_layout(geometry, settings)?;
    validate_print_page_size(geometry, &layout)?;
    let raster = render_cover_raster(geometry, artwork, DPI_300)?;
    let pixel_size = (raster.width, raster.height);
    let bytes = save_document(
        build_print_document(geometry, raster, settings, layout)?,
        path,
    )?;
    Ok(CoverExportReport {
        path: path.to_path_buf(),
        kind: CoverExportKind::PrintPdf,
        pages: 1,
        width_mm: geometry.full_width_mm,
        height_mm: geometry.full_height_mm,
        pixel_size: Some(pixel_size),
        bytes,
        duration_ms: started.elapsed().as_millis(),
    })
}

pub fn export_print_png(
    geometry: &CoverGeometry,
    artwork: &CoverArtwork,
    path: &Path,
) -> Result<CoverExportReport> {
    let started = Instant::now();
    let raster = render_cover_raster(geometry, artwork, DPI_300)?;
    let bytes = encode_png_300_dpi(&raster)?;
    let written = save_bytes_atomic(path, &bytes)?;
    Ok(CoverExportReport {
        path: path.to_path_buf(),
        kind: CoverExportKind::Png300,
        pages: 1,
        width_mm: geometry.full_width_mm,
        height_mm: geometry.full_height_mm,
        pixel_size: Some((raster.width, raster.height)),
        bytes: written,
        duration_ms: started.elapsed().as_millis(),
    })
}

pub fn print_page_layout(
    geometry: &CoverGeometry,
    settings: &CoverSettings,
) -> Result<PrintPageLayout> {
    if let Some((sheet_width, sheet_height)) = settings.print_sheet.size_mm() {
        let fits_unrotated = geometry.full_width_mm <= sheet_width + 0.01
            && geometry.full_height_mm <= sheet_height + 0.01;
        let fits_rotated = geometry.full_height_mm <= sheet_width + 0.01
            && geometry.full_width_mm <= sheet_height + 0.01;
        let rotated_90 = !fits_unrotated && fits_rotated;
        if !fits_unrotated && !fits_rotated {
            bail!(
                "The {:.1} x {:.1} mm cover does not fit {} without scaling. Choose Cover size or a larger print page.",
                geometry.full_width_mm,
                geometry.full_height_mm,
                settings.print_sheet.label()
            );
        }
        let (used_width, used_height) = if rotated_90 {
            (geometry.full_height_mm, geometry.full_width_mm)
        } else {
            (geometry.full_width_mm, geometry.full_height_mm)
        };
        return Ok(PrintPageLayout {
            page_width_mm: sheet_width,
            page_height_mm: sheet_height,
            cover_x_mm: (sheet_width - used_width) * 0.5,
            cover_y_mm: (sheet_height - used_height) * 0.5,
            rotated_90,
        });
    }

    let margin = if settings.include_trim_marks {
        MARK_MARGIN_MM
    } else {
        0.0
    };
    Ok(PrintPageLayout {
        page_width_mm: geometry.full_width_mm + margin * 2.0,
        page_height_mm: geometry.full_height_mm + margin * 2.0,
        cover_x_mm: margin,
        cover_y_mm: margin,
        rotated_90: false,
    })
}

fn validate_print_page_size(geometry: &CoverGeometry, layout: &PrintPageLayout) -> Result<()> {
    let width_pt = mm_to_pt(layout.page_width_mm);
    let height_pt = mm_to_pt(layout.page_height_mm);
    if width_pt > 14_400.0 || height_pt > 14_400.0 {
        bail!(
            "The print page is {:.1} x {:.1} mm, which exceeds the 200 inch PDF page limit. \
             Choose a smaller print page or the tiled cutting template.",
            layout.page_width_mm,
            layout.page_height_mm
        );
    }
    let (used_width, used_height) = if layout.rotated_90 {
        (geometry.full_height_mm, geometry.full_width_mm)
    } else {
        (geometry.full_width_mm, geometry.full_height_mm)
    };
    if layout.page_width_mm < used_width - 0.01 || layout.page_height_mm < used_height - 0.01 {
        bail!("The print page is smaller than the cover.");
    }
    Ok(())
}

fn build_print_document(
    geometry: &CoverGeometry,
    raster: RasterImage,
    settings: &CoverSettings,
    layout: PrintPageLayout,
) -> Result<Document> {
    let mut document = Document::with_version("1.4");
    let page_width_pt = mm_to_pt(layout.page_width_mm);
    let page_height_pt = mm_to_pt(layout.page_height_mm);
    let mut image_stream = Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => i64::from(raster.width),
            "Height" => i64::from(raster.height),
            "ColorSpace" => "DeviceRGB",
            "BitsPerComponent" => 8,
        },
        raster.rgb,
    );
    image_stream.compress()?;
    let image_id = document.add_object(Object::Stream(image_stream));
    let cover_width_pt = mm_to_pt(geometry.full_width_mm);
    let cover_height_pt = mm_to_pt(geometry.full_height_mm);
    let cover_x_pt = mm_to_pt(layout.cover_x_mm);
    let cover_y_pt = mm_to_pt(layout.cover_y_mm);
    let mut content = String::new();
    let _ = writeln!(
        content,
        "1 1 1 rg 0 0 {} {} re f",
        number(page_width_pt),
        number(page_height_pt)
    );
    if layout.rotated_90 {
        let _ = writeln!(
            content,
            "q\n0 {} {} 0 {} {} cm\n/Im0 Do\nQ",
            number(-cover_width_pt),
            number(cover_height_pt),
            number(cover_x_pt),
            number(page_height_pt - cover_y_pt)
        );
    } else {
        let _ = writeln!(
            content,
            "q\n{} 0 0 {} {} {} cm\n/Im0 Do\nQ",
            number(cover_width_pt),
            number(cover_height_pt),
            number(cover_x_pt),
            number(page_height_pt - cover_y_pt - cover_height_pt)
        );
    }
    append_marks(&mut content, geometry, settings, layout, page_height_pt)?;
    let mut content_stream = Stream::new(Dictionary::new(), content.into_bytes());
    content_stream.compress()?;
    let content_id = document.add_object(Object::Stream(content_stream));
    let pages_id = document.new_object_id();
    let page_id = document.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => Object::Reference(pages_id),
        "MediaBox" => object_array(&[0.0, 0.0, page_width_pt, page_height_pt]),
        "Resources" => dictionary! {
            "ProcSet" => Object::Array(vec![
                Object::Name(b"PDF".to_vec()),
                Object::Name(b"ImageC".to_vec()),
            ]),
            "XObject" => dictionary! {
                "Im0" => Object::Reference(image_id),
            },
        },
        "Contents" => Object::Reference(content_id),
    });
    finish_document(
        &mut document,
        pages_id,
        vec![Object::Reference(page_id)],
        "FolioFold print-ready cover",
    );
    Ok(document)
}

fn append_marks(
    content: &mut String,
    geometry: &CoverGeometry,
    settings: &CoverSettings,
    layout: PrintPageLayout,
    page_height_pt: f64,
) -> Result<()> {
    let segments =
        mark_segments_with_margins(geometry, settings, layout.cover_margins_mm(geometry));
    if segments.is_empty() {
        return Ok(());
    }
    let _ = writeln!(
        content,
        "q\n{} w {:.4} {:.4} {:.4} RG",
        number(MARK_STROKE_PT),
        f64::from(MARK_COLOR_RGB[0]) / 255.0,
        f64::from(MARK_COLOR_RGB[1]) / 255.0,
        f64::from(MARK_COLOR_RGB[2]) / 255.0
    );
    for mark in segments {
        let Some((a, b)) = clip_mark(mark, geometry, layout) else {
            continue;
        };
        let _ = writeln!(
            content,
            "{} {} m {} {} l S",
            number(mm_to_pt(a.x)),
            number(page_height_pt - mm_to_pt(a.y)),
            number(mm_to_pt(b.x)),
            number(page_height_pt - mm_to_pt(b.y))
        );
    }
    content.push_str("Q\n");
    Ok(())
}

fn clip_mark(
    mark: MarkSegment,
    geometry: &CoverGeometry,
    layout: PrintPageLayout,
) -> Option<(PointMm, PointMm)> {
    let a = local_to_page(mark.a, geometry, layout);
    let b = local_to_page(mark.b, geometry, layout);
    clip_segment_to_page(a, b, layout.page_width_mm, layout.page_height_mm)
}

fn local_to_page(point: PointMm, geometry: &CoverGeometry, layout: PrintPageLayout) -> PointMm {
    if layout.rotated_90 {
        PointMm::new(
            layout.cover_x_mm + geometry.full_height_mm - point.y,
            layout.cover_y_mm + point.x,
        )
    } else {
        PointMm::new(layout.cover_x_mm + point.x, layout.cover_y_mm + point.y)
    }
}

fn clip_segment_to_page(
    a: PointMm,
    b: PointMm,
    width: f64,
    height: f64,
) -> Option<(PointMm, PointMm)> {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let mut t0 = 0.0;
    let mut t1 = 1.0;
    for (p, q) in [
        (-dx, a.x),
        (dx, width - a.x),
        (-dy, a.y),
        (dy, height - a.y),
    ] {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    Some((
        PointMm::new(a.x + dx * t0, a.y + dy * t0),
        PointMm::new(a.x + dx * t1, a.y + dy * t1),
    ))
}

fn finish_document(
    document: &mut Document,
    pages_id: lopdf::ObjectId,
    kids: Vec<Object>,
    title: &str,
) {
    let page_count = kids.len();
    document.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => Object::Array(kids),
            "Count" => i64::try_from(page_count).unwrap_or(0),
        }),
    );
    let catalog_id = document.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => Object::Reference(pages_id),
    });
    document.trailer.set("Root", Object::Reference(catalog_id));
    let info_id = document.add_object(dictionary! {
        "Title" => pdf_text_string(title),
        "Creator" => Object::string_literal("FolioFold Cover & Case Studio"),
        "Producer" => Object::string_literal(format!("FolioFold {}", env!("CARGO_PKG_VERSION"))),
    });
    document.trailer.set("Info", Object::Reference(info_id));
}

fn template_page_content(
    geometry: &CoverGeometry,
    settings: &CoverSettings,
    tile: &TemplateTile,
    tile_total: usize,
    sheet_width_mm: f64,
    sheet_height_mm: f64,
) -> String {
    let margin = settings.template_margin_mm;
    let page_width_pt = mm_to_pt(sheet_width_mm);
    let page_height_pt = mm_to_pt(sheet_height_mm);
    let margin_pt = mm_to_pt(margin);
    let translate_x = mm_to_pt(margin - tile.offset_x_mm);
    let translate_y =
        mm_to_pt(sheet_height_mm - margin - geometry.full_height_mm + tile.offset_y_mm);
    let mut content = String::new();
    let _ = writeln!(
        content,
        "q\n{} {} {} {} re W n\n1 0 0 1 {} {} cm",
        number(margin_pt),
        number(margin_pt),
        number(page_width_pt - margin_pt * 2.0),
        number(page_height_pt - margin_pt * 2.0),
        number(translate_x),
        number(translate_y)
    );
    draw_template_geometry(&mut content, geometry, settings);
    content.push_str("Q\n");

    // The full-wrap cut outline and page-corner registration marks are the
    // alignment references. Keeping the outer margin free for headers and
    // footers avoids the clipped-corner-tick problem of earlier templates.
    let compact = margin < 8.0;
    let header_font = if compact { 4.8 } else { 6.5 };
    let footer_font = if compact { 4.8 } else { 6.0 };
    let header_first = page_height_pt - mm_to_pt(margin * if compact { 0.45 } else { 0.30 });
    let header_second = page_height_pt - mm_to_pt(margin * 0.68);
    let footer_first = mm_to_pt(margin * if compact { 0.45 } else { 0.68 });
    let footer_second = mm_to_pt(margin * 0.30);

    let header = format!(
        "FOLIOFOLD {}  /  COVER & CASE CUTTING + SCORING TEMPLATE  /  {}  /  1:1 MM",
        env!("CARGO_PKG_VERSION"),
        geometry.style.short_label().to_uppercase()
    );
    pdf_text(&mut content, margin_pt, header_first, header_font, &header);
    if !compact {
        let tile_header = format!(
            "TILE {:02}/{:02}  /  COLUMN {} OF {}  /  ROW {} OF {}  /  OVERLAP {:.1} MM",
            tile.index,
            tile_total,
            tile.column,
            tile.columns,
            tile.row,
            tile.rows,
            settings.template_overlap_mm
        );
        pdf_text(
            &mut content,
            margin_pt,
            header_second,
            header_font - 0.7,
            &tile_header,
        );
    }

    let footer = format!(
        "CUT SOLID  /  SCORE + FOLD DASHED  /  GUIDE DOTTED  /  SHEET {}/{}  /  {:.1} x {:.1} MM",
        tile.index, tile_total, geometry.full_width_mm, geometry.full_height_mm
    );
    pdf_text(&mut content, margin_pt, footer_first, footer_font, &footer);
    if !compact {
        let pieces = cut_list_line(geometry);
        pdf_text(
            &mut content,
            margin_pt,
            footer_second,
            footer_font - 0.2,
            &pieces,
        );
    }

    draw_registration_marks(&mut content, page_width_pt, page_height_pt, margin_pt);
    content
}

fn draw_template_geometry(
    content: &mut String,
    geometry: &CoverGeometry,
    settings: &CoverSettings,
) {
    let full_height = geometry.full_height_mm;
    let cut = rect_to_pdf(geometry.full_rect(), full_height);
    set_stroke(content, 0.0, 0.6);
    stroke_pdf_rect(content, cut);

    match geometry.style {
        CoverStyle::Softcover => {
            if settings.softcover_bleed {
                let trim = RectMm::new(
                    geometry.bleed_mm,
                    geometry.bleed_mm,
                    geometry.trim_width_mm * 2.0 + geometry.spine_width_mm,
                    geometry.trim_height_mm,
                );
                set_dash(content, &[2.0, 2.0]);
                set_stroke(content, 0.45, 0.35);
                stroke_pdf_rect(content, rect_to_pdf(trim, full_height));
                set_solid_dash(content);
            }
            set_dash(content, &[3.0, 2.0]);
            set_stroke(content, 0.15, 0.45);
            for line in &geometry.score_lines {
                stroke_pdf_line(content, line_to_pdf(*line, full_height));
            }
            set_solid_dash(content);
            set_stroke(content, 0.35, 0.5);
            centered_label(
                content,
                geometry.back_panel,
                &format!(
                    "BACK {:.1} x {:.1} MM",
                    geometry.trim_width_mm, geometry.trim_height_mm
                ),
                full_height,
            );
            centered_label(
                content,
                geometry.front_panel,
                &format!(
                    "FRONT {:.1} x {:.1} MM",
                    geometry.trim_width_mm, geometry.trim_height_mm
                ),
                full_height,
            );
            centered_label(
                content,
                geometry.spine_panel,
                &format!("SPINE {:.1} MM", geometry.spine_width_mm),
                full_height,
            );
        }
        CoverStyle::Hardcover => {
            set_dash(content, &[2.0, 2.0]);
            set_stroke(content, 0.45, 0.35);
            stroke_pdf_rect(content, rect_to_pdf(geometry.case_rect, full_height));
            for board in &geometry.boards {
                stroke_pdf_rect(content, rect_to_pdf(*board, full_height));
            }
            if let Some(strip) = geometry.spine_strip {
                stroke_pdf_rect(content, rect_to_pdf(strip, full_height));
            }
            set_solid_dash(content);
            set_dash(content, &[3.0, 2.0]);
            set_stroke(content, 0.15, 0.45);
            for line in &geometry.hinge_lines {
                stroke_pdf_line(content, line_to_pdf(*line, full_height));
            }
            set_solid_dash(content);
            if let Some(gesso) = geometry.gesso_panel {
                set_dash(content, &[1.0, 2.0]);
                set_stroke(content, 0.42, 0.35);
                stroke_pdf_rect(content, rect_to_pdf(gesso, full_height));
                set_solid_dash(content);
                centered_label(
                    content,
                    gesso,
                    &format!("GESSO PANEL {:.1} x {:.1} MM", gesso.width, gesso.height),
                    full_height,
                );
            }
            set_stroke(content, 0.35, 0.5);
            centered_label(
                content,
                geometry.back_panel,
                &format!(
                    "BACK BOARD {:.1} x {:.1} MM",
                    geometry.back_panel.width, geometry.back_panel.height
                ),
                full_height,
            );
            centered_label(
                content,
                geometry.front_panel,
                &format!(
                    "FRONT BOARD {:.1} x {:.1} MM",
                    geometry.front_panel.width, geometry.front_panel.height
                ),
                full_height,
            );
            if let Some(strip) = geometry.spine_strip {
                centered_label(
                    content,
                    strip,
                    &format!("SPINE STRIP {:.1} MM", strip.width),
                    full_height,
                );
            }
        }
    }

    set_stroke(content, 0.0, 0.4);
    dimension_h(
        content,
        geometry.full_width_mm,
        5.0,
        full_height,
        0.0,
        &format!("{:.1} MM", geometry.full_width_mm),
    );
    dimension_v(
        content,
        geometry.full_height_mm,
        5.0,
        &format!("{:.1} MM", geometry.full_height_mm),
    );
    dimension_h(
        content,
        geometry.spine_width_mm,
        geometry.spine_panel.y + 8.0,
        full_height,
        geometry.spine_panel.x,
        &format!("SPINE {:.1} MM", geometry.spine_width_mm),
    );
}

fn cut_list_line(geometry: &CoverGeometry) -> String {
    match geometry.style {
        CoverStyle::Softcover => format!(
            "FULL WRAP {:.1} x {:.1} MM  /  TRIM {:.1} x {:.1} MM  /  SPINE {:.1} MM  /  BLEED {:.1} MM",
            geometry.full_width_mm,
            geometry.full_height_mm,
            geometry.trim_width_mm,
            geometry.trim_height_mm,
            geometry.spine_width_mm,
            geometry.bleed_mm
        ),
        CoverStyle::Hardcover => {
            let board = geometry
                .pieces
                .iter()
                .find(|piece| piece.name == "Front Board");
            let strip = geometry
                .pieces
                .iter()
                .find(|piece| piece.name == "Spine Strip");
            format!(
                "CLOTH WRAP {:.1} x {:.1} MM  /  BOARDS {:.1} x {:.1} MM x2  /  SPINE STRIP {:.1} x {:.1} MM  /  TURN-IN {:.1} MM",
                geometry.full_width_mm,
                geometry.full_height_mm,
                board.map(|piece| piece.width_mm).unwrap_or_default(),
                board.map(|piece| piece.height_mm).unwrap_or_default(),
                strip.map(|piece| piece.width_mm).unwrap_or_default(),
                strip.map(|piece| piece.height_mm).unwrap_or_default(),
                geometry.turn_in_mm
            )
        }
    }
}

fn draw_registration_marks(
    content: &mut String,
    page_width_pt: f64,
    page_height_pt: f64,
    margin_pt: f64,
) {
    set_stroke(content, 0.0, 0.5);
    let length = (margin_pt * 0.30).clamp(2.0, 4.0 * PT_PER_MM);
    for (x, y) in [
        (margin_pt, margin_pt),
        (page_width_pt - margin_pt, margin_pt),
        (margin_pt, page_height_pt - margin_pt),
        (page_width_pt - margin_pt, page_height_pt - margin_pt),
    ] {
        let _ = writeln!(
            content,
            "{} {} m {} {} l S\n{} {} m {} {} l S\n{} {} m {} {} l S",
            number(x - length),
            number(y),
            number(x + length),
            number(y),
            number(x),
            number(y - length),
            number(x),
            number(y + length),
            number(x),
            number(y),
            number(x),
            number(y)
        );
        let _ = writeln!(
            content,
            "{} {} {} {} re S",
            number(x - 2.5),
            number(y - 2.5),
            5.0,
            5.0
        );
    }
}

#[derive(Clone, Copy)]
struct PdfRect {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

fn rect_to_pdf(rect: RectMm, full_height_mm: f64) -> PdfRect {
    PdfRect {
        x0: mm_to_pt(rect.x),
        y0: mm_to_pt(full_height_mm - rect.bottom()),
        x1: mm_to_pt(rect.right()),
        y1: mm_to_pt(full_height_mm - rect.y),
    }
}

fn line_to_pdf(line: LineMm, full_height_mm: f64) -> (f64, f64, f64, f64) {
    (
        mm_to_pt(line.a.x),
        mm_to_pt(full_height_mm - line.a.y),
        mm_to_pt(line.b.x),
        mm_to_pt(full_height_mm - line.b.y),
    )
}

fn stroke_pdf_rect(content: &mut String, rect: PdfRect) {
    let _ = writeln!(
        content,
        "{} {} {} {} re S",
        number(rect.x0),
        number(rect.y0),
        number(rect.x1 - rect.x0),
        number(rect.y1 - rect.y0)
    );
}

fn stroke_pdf_line(content: &mut String, line: (f64, f64, f64, f64)) {
    let _ = writeln!(
        content,
        "{} {} m {} {} l S",
        number(line.0),
        number(line.1),
        number(line.2),
        number(line.3)
    );
}

fn set_stroke(content: &mut String, gray: f64, width: f64) {
    let _ = writeln!(content, "{} G\n{} w", number(gray), number(width));
}

fn set_dash(content: &mut String, pattern: &[f64]) {
    let pattern = pattern
        .iter()
        .map(|value| number(*value))
        .collect::<Vec<_>>()
        .join(" ");
    let _ = writeln!(content, "[{pattern}] 0 d");
}

fn set_solid_dash(content: &mut String) {
    content.push_str("[] 0 d\n");
}

fn dimension_h(
    content: &mut String,
    value: f64,
    y_mm: f64,
    full_height_mm: f64,
    x0_mm: f64,
    label: &str,
) {
    let y = mm_to_pt(full_height_mm - y_mm);
    let x0 = mm_to_pt(x0_mm);
    let x1 = mm_to_pt(x0_mm + value);
    let tick = 1.5 * PT_PER_MM;
    let _ = writeln!(
        content,
        "{} {} m {} {} l S\n{} {} m {} {} l S\n{} {} m {} {} l S",
        number(x0),
        number(y),
        number(x1),
        number(y),
        number(x0),
        number(y - tick),
        number(x0),
        number(y + tick),
        number(x1),
        number(y - tick),
        number(x1),
        number(y + tick)
    );
    let width = label.chars().count() as f64 * 3.0;
    pdf_text(
        content,
        (x0 + x1) * 0.5 - width * 0.5,
        y + 2.0 * PT_PER_MM,
        5.5,
        label,
    );
}

fn dimension_v(content: &mut String, value: f64, x_mm: f64, label: &str) {
    let x = mm_to_pt(x_mm);
    let y0 = 0.0;
    let y1 = mm_to_pt(value);
    let tick = 1.5 * PT_PER_MM;
    let _ = writeln!(
        content,
        "{} {} m {} {} l S\n{} {} m {} {} l S\n{} {} m {} {} l S",
        number(x),
        number(y0),
        number(x),
        number(y1),
        number(x - tick),
        number(y0),
        number(x + tick),
        number(y0),
        number(x - tick),
        number(y1),
        number(x + tick),
        number(y1)
    );
    pdf_text(content, x + 2.0 * PT_PER_MM, y1 * 0.5, 5.5, label);
}

fn centered_label(content: &mut String, rect: RectMm, label: &str, full_height_mm: f64) {
    let available = mm_to_pt(rect.width) * 0.92;
    let estimated_at_full_size = label.chars().count() as f64 * 5.5 * 0.55;
    let scale = (available / estimated_at_full_size.max(0.1)).min(1.0);
    let size = (5.5 * scale).clamp(3.0, 5.5);
    if size < 3.5 || estimated_at_full_size * (size / 5.5) > available + 1.0 {
        // Labels on very narrow spine strips would overlap the boards. The
        // cut list/footer still carries the exact dimension.
        return;
    }
    let width = label.chars().count() as f64 * size * 0.55;
    let x = mm_to_pt(rect.center().x) - width * 0.5;
    let y = mm_to_pt(full_height_mm - rect.center().y);
    pdf_text(content, x, y, size, label);
}

fn pdf_text(content: &mut String, x: f64, y: f64, size: f64, text: &str) {
    let _ = writeln!(
        content,
        "BT\n/F1 {} Tf\n0 g\n1 0 0 1 {} {} Tm\n({}) Tj\nET",
        number(size),
        number(x),
        number(y),
        escape_pdf_string(text)
    );
}

fn escape_pdf_string(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '\\' => output.push_str("\\\\"),
            '(' => output.push_str("\\("),
            ')' => output.push_str("\\)"),
            character if character.is_ascii() => output.push(character),
            _ => output.push('?'),
        }
    }
    output
}

fn pdf_text_string(value: &str) -> Object {
    if value.is_ascii() {
        Object::string_literal(value)
    } else {
        let mut bytes = vec![0xFE, 0xFF];
        for unit in value.encode_utf16() {
            bytes.extend_from_slice(&unit.to_be_bytes());
        }
        Object::String(bytes, lopdf::StringFormat::Literal)
    }
}

fn object_array(values: &[f64]) -> Object {
    Object::Array(
        values
            .iter()
            .map(|value| Object::Real(*value as f32))
            .collect(),
    )
}

fn number(value: f64) -> String {
    if value.abs() < 0.000_5 {
        "0".to_string()
    } else {
        format!("{value:.3}")
    }
}

fn encode_png_300_dpi(raster: &RasterImage) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut output, raster.width, raster.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_pixel_dims(Some(png::PixelDimensions {
            xppu: PX_PER_METER_300_DPI,
            yppu: PX_PER_METER_300_DPI,
            unit: png::Unit::Meter,
        }));
        let mut writer = encoder
            .write_header()
            .context("Could not start the PNG encoder")?;
        writer
            .write_image_data(&raster.rgb)
            .context("Could not write the 300 DPI PNG")?;
        writer
            .finish()
            .context("Could not finish the 300 DPI PNG")?;
    }
    Ok(output)
}

fn save_document(mut document: Document, path: &Path) -> Result<u64> {
    let mut bytes = Vec::new();
    document
        .save_to(&mut bytes)
        .with_context(|| format!("Could not serialize {}", path.display()))?;
    save_bytes_atomic(path, &bytes)
}

fn save_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<u64> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).with_context(|| format!("Could not create {}", parent.display()))?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)
        .with_context(|| format!("Could not create a temporary file in {}", parent.display()))?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary
        .persist(path)
        .map_err(|error| error.error)
        .with_context(|| format!("Could not replace {}", path.display()))?;
    Ok(bytes.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cover_calc::{BoardPreset, TemplateSheet, TextPaper};
    use crate::cover_calc::{CoverSettings, CoverStyle};
    use lopdf::Document;

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 0.02,
            "expected {expected}, got {actual}"
        );
    }

    fn softcover() -> (CoverSettings, CoverGeometry) {
        let settings = CoverSettings {
            style: CoverStyle::Softcover,
            trim_width_mm: 148.0,
            trim_height_mm: 210.0,
            sheet_count: 100,
            swell_percent: 0.0,
            softcover_bleed: true,
            softcover_bleed_mm: 3.0,
            ..CoverSettings::default()
        };
        let geometry = settings.build_geometry().expect("geometry");
        (settings, geometry)
    }

    fn hardcover() -> (CoverSettings, CoverGeometry) {
        let settings = CoverSettings {
            style: CoverStyle::Hardcover,
            trim_width_mm: 148.0,
            trim_height_mm: 210.0,
            sheet_count: 120,
            swell_percent: 0.0,
            paper: TextPaper::Bond20ShortGrain,
            board: BoardPreset::Pt60,
            template_sheet: TemplateSheet::LetterLandscape,
            ..CoverSettings::default()
        };
        let geometry = settings.build_geometry().expect("geometry");
        (settings, geometry)
    }

    fn page_boxes(path: &Path) -> Vec<[f64; 4]> {
        let document = Document::load(path).expect("load PDF");
        document
            .get_pages()
            .values()
            .map(|page_id| {
                let page = document.get_dictionary(*page_id).expect("page");
                let media = page.get(b"MediaBox").expect("MediaBox").as_array().unwrap();
                [
                    media[0].as_float().unwrap() as f64,
                    media[1].as_float().unwrap() as f64,
                    media[2].as_float().unwrap() as f64,
                    media[3].as_float().unwrap() as f64,
                ]
            })
            .collect()
    }

    #[test]
    fn tiling_counts_and_offsets_are_one_to_one() {
        let tiles = tile_layout(351.0, 253.0, 279.4, 215.9, 10.0, 10.0).expect("tiles");
        assert_eq!(tiles.len(), 4);
        assert_eq!((tiles[0].columns, tiles[0].rows), (2, 2));
        close(tiles[0].offset_x_mm, 0.0);
        close(tiles[1].offset_x_mm, 249.4);
        close(tiles[2].offset_y_mm, 185.9);
        let single = tile_layout(300.0, 200.0, 431.8, 279.4, 10.0, 10.0).expect("tiles");
        assert_eq!(single.len(), 1);
        assert!(tile_layout(351.0, 253.0, 279.4, 215.9, f64::NAN, 10.0).is_err());
        assert!(tile_layout(351.0, 253.0, 279.4, 215.9, -1.0, 10.0).is_err());
        assert!(tile_layout(351.0, 253.0, 279.4, 215.9, 10.0, f64::NAN).is_err());
    }

    #[test]
    fn template_pdf_tiles_and_uses_exact_sheet_sizes() {
        let (settings, geometry) = hardcover();
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("template.pdf");
        let report = export_template_pdf(&geometry, &settings, &path).expect("template");
        let expected = template_page_count(&geometry, &settings).expect("count");
        assert_eq!(report.pages, expected);
        assert!(report.pages > 1);
        let boxes = page_boxes(&path);
        assert_eq!(boxes.len(), expected);
        for media in boxes {
            close(media[2], 279.4 * PT_PER_MM);
            close(media[3], 215.9 * PT_PER_MM);
        }
    }

    #[test]
    fn small_case_template_fits_one_tabloid_sheet() {
        let (mut settings, geometry) = hardcover();
        settings.template_sheet = TemplateSheet::TabloidLandscape;
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("template.pdf");
        let report = export_template_pdf(&geometry, &settings, &path).expect("template");
        assert_eq!(report.pages, 1);
    }

    #[test]
    fn compact_template_margin_still_exports() {
        let (mut settings, geometry) = hardcover();
        settings.template_margin_mm = 3.0;
        settings.template_overlap_mm = 3.0;
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("compact-template.pdf");
        let report = export_template_pdf(&geometry, &settings, &path).expect("compact template");
        assert!(report.pages > 0);
        assert!(path.is_file());
    }

    #[test]
    fn print_pdf_page_adds_mark_margin_and_keeps_raster_300_dpi() {
        let (settings, geometry) = softcover();
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("cover.pdf");
        let report =
            export_print_pdf(&geometry, &CoverArtwork::default(), &settings, &path).expect("pdf");
        assert_eq!(report.pages, 1);
        assert_eq!(report.pixel_size, Some(geometry.pixel_size_300()));
        let boxes = page_boxes(&path);
        let margin = crate::cover_marks::MARK_MARGIN_MM;
        close(
            boxes[0][2],
            (geometry.full_width_mm + margin * 2.0) * PT_PER_MM,
        );
        close(
            boxes[0][3],
            (geometry.full_height_mm + margin * 2.0) * PT_PER_MM,
        );
        let pixel_size = report.pixel_size.expect("pixel size");
        let effective_dpi = f64::from(pixel_size.0) / (geometry.full_width_mm * PT_PER_MM / 72.0);
        assert!((effective_dpi - 300.0).abs() < 0.5);
        let document = Document::load(&path).expect("load");
        let image = document.objects.values().find_map(|object| {
            let Object::Stream(stream) = object else {
                return None;
            };
            stream
                .dict
                .get(b"Subtype")
                .ok()
                .and_then(|value| value.as_name().ok())
                .filter(|name| *name == b"Image")
                .map(|_| stream)
        });
        let image = image.expect("image XObject");
        let expected = geometry.pixel_size_300();
        assert_eq!(
            image.dict.get(b"Width").unwrap().as_i64().unwrap(),
            i64::from(expected.0)
        );
        assert_eq!(
            image.dict.get(b"Height").unwrap().as_i64().unwrap(),
            i64::from(expected.1)
        );
        let page_id = *document.get_pages().values().next().expect("page id");
        let content = document.get_page_content(page_id);
        let content = String::from_utf8_lossy(&content);
        assert!(content.contains("0.250 w"));
        assert!(content.contains("0.1333 0.1333 0.1333 RG"));
    }

    #[test]
    fn print_pdf_without_marks_retains_exact_cover_page() {
        let (mut settings, geometry) = softcover();
        settings.include_trim_marks = false;
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("cover.pdf");
        export_print_pdf(&geometry, &CoverArtwork::default(), &settings, &path).expect("pdf");
        let boxes = page_boxes(&path);
        close(boxes[0][2], geometry.full_width_mm * PT_PER_MM);
        close(boxes[0][3], geometry.full_height_mm * PT_PER_MM);
        let document = Document::load(&path).expect("load");
        let page_id = *document.get_pages().values().next().expect("page id");
        let content = document.get_page_content(page_id);
        let content = String::from_utf8_lossy(&content);
        assert!(!content.contains("0.250 w"));
    }

    #[test]
    fn portrait_sheet_rotates_a_small_cover_to_fit() {
        let settings = CoverSettings {
            style: CoverStyle::Softcover,
            trim_width_mm: 110.0,
            trim_height_mm: 150.0,
            sheet_count: 50,
            swell_percent: 0.0,
            print_sheet: crate::cover_calc::PrintSheet::LetterPortrait,
            ..CoverSettings::default()
        };
        let geometry = settings.build_geometry().expect("geometry");
        let layout = print_page_layout(&geometry, &settings).expect("layout");
        assert!(layout.rotated_90);
        close(layout.page_width_mm, 215.9);
        close(layout.page_height_mm, 279.4);
    }

    #[test]
    fn portrait_sheet_export_uses_a_rotated_image_matrix() {
        let settings = CoverSettings {
            style: CoverStyle::Softcover,
            trim_width_mm: 110.0,
            trim_height_mm: 150.0,
            sheet_count: 50,
            swell_percent: 0.0,
            print_sheet: crate::cover_calc::PrintSheet::LetterPortrait,
            ..CoverSettings::default()
        };
        let geometry = settings.build_geometry().expect("geometry");
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("rotated-cover.pdf");
        export_print_pdf(&geometry, &CoverArtwork::default(), &settings, &path).expect("pdf");
        let document = Document::load(&path).expect("load");
        let page_id = *document.get_pages().values().next().expect("page id");
        let content = document.get_page_content(page_id);
        let content = String::from_utf8_lossy(&content);
        assert!(content.contains("q\n0 -"));
        let boxes = page_boxes(&path);
        close(boxes[0][2], 215.9 * PT_PER_MM);
        close(boxes[0][3], 279.4 * PT_PER_MM);
    }

    #[test]
    fn page_clipping_crops_marks_outside_the_media_box() {
        let clipped =
            clip_segment_to_page(PointMm::new(-2.0, 5.0), PointMm::new(4.0, 5.0), 10.0, 10.0)
                .expect("clipped");
        close(clipped.0.x, 0.0);
        close(clipped.1.x, 4.0);
    }

    #[test]
    fn png_has_exact_300_dpi_pixel_dimensions_and_phys() {
        let (_settings, geometry) = softcover();
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("cover.png");
        let report = export_print_png(&geometry, &CoverArtwork::default(), &path).expect("png");
        let (expected_width, expected_height) = geometry.pixel_size_300();
        assert_eq!(report.pixel_size, Some((expected_width, expected_height)));
        let decoder = png::Decoder::new(std::io::BufReader::new(
            fs::File::open(&path).expect("open png"),
        ));
        let reader = decoder.read_info().expect("png info");
        assert_eq!(
            (reader.info().width, reader.info().height),
            (expected_width, expected_height)
        );
        let dims = reader.info().pixel_dims.expect("pHYs");
        assert_eq!(dims.xppu, PX_PER_METER_300_DPI);
        assert_eq!(dims.yppu, PX_PER_METER_300_DPI);
        assert_eq!(dims.unit, png::Unit::Meter);
    }

    #[test]
    fn legal_print_sheets_layout_upright_and_rotated() {
        let base = CoverSettings {
            style: CoverStyle::Softcover,
            trim_width_mm: 120.0,
            trim_height_mm: 190.0,
            sheet_count: 50,
            swell_percent: 0.0,
            softcover_bleed: true,
            softcover_bleed_mm: 3.0,
            ..CoverSettings::default()
        };
        let geometry = base.build_geometry().expect("geometry");
        close(geometry.full_width_mm, 251.0);
        close(geometry.full_height_mm, 196.0);

        let landscape = CoverSettings {
            print_sheet: PrintSheet::LegalLandscape,
            ..base
        };
        let layout = print_page_layout(&geometry, &landscape).expect("legal landscape layout");
        assert!(!layout.rotated_90);
        close(layout.page_width_mm, 355.6);
        close(layout.page_height_mm, 215.9);
        close(layout.cover_x_mm, (355.6 - 251.0) * 0.5);
        close(layout.cover_y_mm, (215.9 - 196.0) * 0.5);
        let margins = layout.cover_margins_mm(&geometry);
        close(margins.top, 9.95);
        close(margins.right, 52.3);
        close(margins.bottom, 9.95);
        close(margins.left, 52.3);

        let portrait = CoverSettings {
            print_sheet: PrintSheet::LegalPortrait,
            ..base
        };
        let layout = print_page_layout(&geometry, &portrait).expect("legal portrait layout");
        assert!(layout.rotated_90);
        close(layout.page_width_mm, 215.9);
        close(layout.page_height_mm, 355.6);
        close(layout.cover_x_mm, (215.9 - 196.0) * 0.5);
        close(layout.cover_y_mm, (355.6 - 251.0) * 0.5);

        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("legal-portrait.pdf");
        export_print_pdf(&geometry, &CoverArtwork::default(), &portrait, &path)
            .expect("legal portrait export");
        let boxes = page_boxes(&path);
        close(boxes[0][2], 215.9 * PT_PER_MM);
        close(boxes[0][3], 355.6 * PT_PER_MM);
        let document = Document::load(&path).expect("load");
        let page_id = *document.get_pages().values().next().expect("page id");
        let content = document.get_page_content(page_id);
        let content = String::from_utf8_lossy(&content);
        assert!(content.contains("q\n0 -"));

        let letter_landscape = CoverSettings {
            print_sheet: PrintSheet::LetterLandscape,
            ..base
        };
        let layout = print_page_layout(&geometry, &letter_landscape).expect("letter landscape");
        assert!(!layout.rotated_90);
        close(layout.page_width_mm, 279.4);
        close(layout.page_height_mm, 215.9);
    }

    #[test]
    fn legal_template_sheets_tile_and_export_exact_sheet_sizes() {
        let base = CoverSettings {
            style: CoverStyle::Softcover,
            trim_width_mm: 100.0,
            trim_height_mm: 140.0,
            sheet_count: 50,
            swell_percent: 0.0,
            softcover_bleed: true,
            softcover_bleed_mm: 3.0,
            ..CoverSettings::default()
        };
        let geometry = base.build_geometry().expect("geometry");
        close(geometry.full_width_mm, 211.0);
        close(geometry.full_height_mm, 146.0);

        let landscape = CoverSettings {
            template_sheet: TemplateSheet::LegalLandscape,
            ..base
        };
        assert_eq!(template_page_count(&geometry, &landscape).unwrap(), 1);
        let portrait = CoverSettings {
            template_sheet: TemplateSheet::LegalPortrait,
            ..base
        };
        assert_eq!(template_page_count(&geometry, &portrait).unwrap(), 2);

        let directory = tempfile::tempdir().expect("tempdir");
        let landscape_path = directory.path().join("legal-landscape-template.pdf");
        let report = export_template_pdf(&geometry, &landscape, &landscape_path).expect("template");
        assert_eq!(report.pages, 1);
        let boxes = page_boxes(&landscape_path);
        close(boxes[0][2], 355.6 * PT_PER_MM);
        close(boxes[0][3], 215.9 * PT_PER_MM);

        let portrait_path = directory.path().join("legal-portrait-template.pdf");
        let report = export_template_pdf(&geometry, &portrait, &portrait_path).expect("template");
        assert_eq!(report.pages, 2);
        for media in page_boxes(&portrait_path) {
            close(media[2], 215.9 * PT_PER_MM);
            close(media[3], 355.6 * PT_PER_MM);
        }
    }

    #[test]
    fn rotated_sheet_margins_map_to_local_cover_edges() {
        let settings = CoverSettings {
            style: CoverStyle::Softcover,
            trim_width_mm: 110.0,
            trim_height_mm: 150.0,
            sheet_count: 50,
            swell_percent: 0.0,
            print_sheet: PrintSheet::LetterPortrait,
            ..CoverSettings::default()
        };
        let geometry = settings.build_geometry().expect("geometry");
        let layout = print_page_layout(&geometry, &settings).expect("layout");
        assert!(layout.rotated_90);
        let margins = layout.cover_margins_mm(&geometry);
        // Local top/bottom map to page right/left (29.95 mm); local left/right
        // map to page top/bottom (24.2 mm) after the 90-degree rotation.
        close(margins.top, (215.9 - geometry.full_height_mm) * 0.5);
        close(margins.bottom, (215.9 - geometry.full_height_mm) * 0.5);
        close(margins.left, (279.4 - geometry.full_width_mm) * 0.5);
        close(margins.right, (279.4 - geometry.full_width_mm) * 0.5);
        assert!((margins.top - margins.left).abs() > 1.0);
    }

    #[test]
    fn cover_size_layout_reports_uniform_mark_margins() {
        let (settings, geometry) = softcover();
        let layout = print_page_layout(&geometry, &settings).expect("layout");
        let margins = layout.cover_margins_mm(&geometry);
        close(margins.top, crate::cover_marks::MARK_MARGIN_MM);
        close(margins.right, crate::cover_marks::MARK_MARGIN_MM);
        close(margins.bottom, crate::cover_marks::MARK_MARGIN_MM);
        close(margins.left, crate::cover_marks::MARK_MARGIN_MM);
        assert!(!layout.rotated_90);
    }
}
