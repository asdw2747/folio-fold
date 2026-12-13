//! Cover artwork decoding, print raster composition, and spine typography.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use anyhow::{bail, Context, Result};
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader};

use crate::cover_calc::{CoverGeometry, CoverStyle, RectMm};

const MAX_IMAGE_PIXELS: u64 = 80_000_000;
const MAX_IMAGE_DIMENSION: u32 = 32_768;
const MAX_IMAGE_ALLOC: u64 = 512 * 1024 * 1024;
const MAX_IMAGE_FILE_BYTES: u64 = 256 * 1024 * 1024;
const PREVIEW_DIMENSION: u32 = 2048;
const MAX_RASTER_PIXELS: u64 = 160_000_000;

/// egui family name for the same Ubuntu Light face used by the raster exporter.
pub const SPINE_FONT_NAME: &str = "FolioFold Spine";

#[derive(Clone)]
pub struct DecodedImage {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub rgba: image::RgbaImage,
    pub preview_width: u32,
    pub preview_height: u32,
    pub preview_rgba: Vec<u8>,
}

impl DecodedImage {
    pub fn new(path: PathBuf, width: u32, height: u32, rgba: Vec<u8>) -> Self {
        let source = image::RgbaImage::from_raw(width, height, rgba)
            .unwrap_or_else(|| image::RgbaImage::new(width.max(1), height.max(1)));
        let (preview_width, preview_height, preview_rgba) =
            make_preview_rgba(&source, PREVIEW_DIMENSION);
        Self {
            path,
            width: source.width(),
            height: source.height(),
            rgba: source,
            preview_width,
            preview_height,
            preview_rgba,
        }
    }

    pub fn preview(&self) -> (u32, u32, &[u8]) {
        (self.preview_width, self.preview_height, &self.preview_rgba)
    }

    pub fn thumbnail_rgba(&self, max_dimension: u32) -> (u32, u32, Vec<u8>) {
        make_preview_rgba(&self.rgba, max_dimension)
    }
}

fn make_preview_rgba(source: &image::RgbaImage, max_dimension: u32) -> (u32, u32, Vec<u8>) {
    let longest = source.width().max(source.height());
    if longest <= max_dimension {
        return (source.width(), source.height(), source.as_raw().clone());
    }
    let scale = f64::from(max_dimension) / f64::from(longest);
    let preview_width = (f64::from(source.width()) * scale).round().max(1.0) as u32;
    let preview_height = (f64::from(source.height()) * scale).round().max(1.0) as u32;
    let resized = image::imageops::resize(
        source,
        preview_width,
        preview_height,
        image::imageops::FilterType::Triangle,
    );
    (preview_width, preview_height, resized.into_raw())
}

fn image_limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_IMAGE_ALLOC);
    limits
}

fn validate_image_dimensions(width: u32, height: u32, path: &Path) -> Result<()> {
    if width == 0 || height == 0 {
        bail!("{} decoded to an empty image.", path.display());
    }
    if width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
        bail!(
            "{} is {} × {} pixels; cover artwork dimensions are limited to {} pixels per side.",
            path.display(),
            width,
            height,
            MAX_IMAGE_DIMENSION
        );
    }
    if u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS {
        bail!(
            "{} is {} × {} pixels; cover artwork is limited to {} megapixels.",
            path.display(),
            width,
            height,
            MAX_IMAGE_PIXELS / 1_000_000
        );
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpineTextDirection {
    #[default]
    BottomToTop,
    TopToBottom,
}

impl SpineTextDirection {
    pub const ALL: [Self; 2] = [Self::BottomToTop, Self::TopToBottom];

    pub const fn label(self) -> &'static str {
        match self {
            Self::BottomToTop => "Bottom → Top",
            Self::TopToBottom => "Top → Bottom",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::BottomToTop => "Bottom→Top",
            Self::TopToBottom => "Top→Bottom",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpineTextAlign {
    Start,
    #[default]
    Center,
    End,
}

impl SpineTextAlign {
    pub const ALL: [Self; 3] = [Self::Start, Self::Center, Self::End];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Start => "Start",
            Self::Center => "Center",
            Self::End => "End",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpineTextStyle {
    pub text: String,
    pub size_mm: f64,
    pub color: [u8; 3],
    pub direction: SpineTextDirection,
    pub alignment: SpineTextAlign,
    pub padding_mm: f64,
}

impl Default for SpineTextStyle {
    fn default() -> Self {
        Self {
            text: String::new(),
            size_mm: 4.0,
            color: [40, 48, 58],
            direction: SpineTextDirection::BottomToTop,
            alignment: SpineTextAlign::Center,
            padding_mm: 5.0,
        }
    }
}

#[derive(Clone)]
pub struct CoverArtwork {
    pub front: Option<Arc<DecodedImage>>,
    pub back: Option<Arc<DecodedImage>>,
    pub spine_text: SpineTextStyle,
    pub background: [u8; 3],
    /// Metadata mirrored from Typeset Studio. These fields are intentionally
    /// data-only in this release; cover typography layout is unchanged.
    pub front_title: String,
    pub front_subtitle: String,
    pub front_author: String,
}

impl Default for CoverArtwork {
    fn default() -> Self {
        Self {
            front: None,
            back: None,
            spine_text: SpineTextStyle::default(),
            background: [239, 236, 227],
            front_title: String::new(),
            front_subtitle: String::new(),
            front_author: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RasterImage {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

impl RasterImage {
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 3] {
        let index = ((y as usize * self.width as usize) + x as usize) * 3;
        [self.rgb[index], self.rgb[index + 1], self.rgb[index + 2]]
    }
}

pub fn load_cover_image(path: &Path) -> Result<Arc<DecodedImage>> {
    let metadata = fs::metadata(path)
        .with_context(|| format!("Could not inspect cover image {}", path.display()))?;
    if metadata.len() > MAX_IMAGE_FILE_BYTES {
        bail!(
            "{} is {:.1} MiB; cover artwork files are limited to {} MiB.",
            path.display(),
            metadata.len() as f64 / (1024.0 * 1024.0),
            MAX_IMAGE_FILE_BYTES / (1024 * 1024)
        );
    }
    let bytes =
        fs::read(path).with_context(|| format!("Could not read cover image {}", path.display()))?;
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let decoded: DynamicImage = if extension == "jxl" {
        let mut decoder = jxl_oxide::integration::JxlDecoder::new(Cursor::new(bytes))
            .with_context(|| format!("Could not decode JPEG XL image {}", path.display()))?;
        decoder
            .set_limits(image_limits())
            .with_context(|| format!("JPEG XL limits rejected {}", path.display()))?;
        let (width, height) = decoder.dimensions();
        validate_image_dimensions(width, height, path)?;
        let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
        let mut decoded = DynamicImage::from_decoder(decoder)
            .with_context(|| format!("Could not decode JPEG XL image {}", path.display()))?;
        decoded.apply_orientation(orientation);
        decoded
    } else {
        let mut reader = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .with_context(|| format!("Could not inspect image {}", path.display()))?;
        reader.limits(image_limits());
        let mut decoder = reader
            .into_decoder()
            .with_context(|| format!("Could not decode image {}", path.display()))?;
        let (width, height) = decoder.dimensions();
        validate_image_dimensions(width, height, path)?;
        let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
        let mut decoded = DynamicImage::from_decoder(decoder)
            .with_context(|| format!("Could not decode image {}", path.display()))?;
        decoded.apply_orientation(orientation);
        decoded
    };
    let rgba = decoded.to_rgba8();
    let (width, height) = rgba.dimensions();
    validate_image_dimensions(width, height, path)?;
    Ok(Arc::new(DecodedImage::new(
        path.to_path_buf(),
        width,
        height,
        rgba.into_raw(),
    )))
}

pub fn render_cover_raster(
    geometry: &CoverGeometry,
    artwork: &CoverArtwork,
    dpi: f64,
) -> Result<RasterImage> {
    if !dpi.is_finite() || dpi <= 0.0 {
        bail!("The output DPI must be greater than zero.");
    }
    let width = ((geometry.full_width_mm / 25.4 * dpi).round().max(1.0) as u32).max(1);
    let height = ((geometry.full_height_mm / 25.4 * dpi).round().max(1.0) as u32).max(1);
    if u64::from(width) * u64::from(height) > MAX_RASTER_PIXELS {
        bail!(
            "The {width} × {height} print raster exceeds the {} megapixel limit.",
            MAX_RASTER_PIXELS / 1_000_000
        );
    }
    let mut rgb = vec![0u8; width as usize * height as usize * 3];
    for pixel in rgb.as_chunks_mut::<3>().0 {
        pixel.copy_from_slice(&artwork.background);
    }

    if let Some(image) = &artwork.back {
        let target = artwork_panel(geometry, true);
        draw_image_cover(&mut rgb, width, height, target, image, dpi);
    }
    if let Some(image) = &artwork.front {
        let target = artwork_panel(geometry, false);
        draw_image_cover(&mut rgb, width, height, target, image, dpi);
    }
    if !artwork.spine_text.text.trim().is_empty() {
        draw_spine_text(&mut rgb, width, height, geometry, &artwork.spine_text, dpi)?;
    }

    Ok(RasterImage { width, height, rgb })
}

/// Softcover artwork extends into the three outside bleed edges; hardcover
/// artwork stays on the boards.
pub fn artwork_panel(geometry: &CoverGeometry, back: bool) -> RectMm {
    let panel = if back {
        geometry.back_panel
    } else {
        geometry.front_panel
    };
    if geometry.style != CoverStyle::Softcover || geometry.bleed_mm <= 0.0 {
        return panel;
    }
    let bleed = geometry.bleed_mm;
    if back {
        RectMm::new(
            panel.x - bleed,
            panel.y - bleed,
            panel.width + bleed,
            panel.height + bleed * 2.0,
        )
    } else {
        RectMm::new(
            panel.x,
            panel.y - bleed,
            panel.width + bleed,
            panel.height + bleed * 2.0,
        )
    }
}

fn draw_image_cover(
    destination: &mut [u8],
    destination_width: u32,
    destination_height: u32,
    target: RectMm,
    image: &DecodedImage,
    dpi: f64,
) {
    let x0 = ((target.x / 25.4 * dpi).round().max(0.0) as i64)
        .clamp(0, i64::from(destination_width)) as u32;
    let y0 = ((target.y / 25.4 * dpi).round().max(0.0) as i64)
        .clamp(0, i64::from(destination_height)) as u32;
    let x1 = (((target.x + target.width) / 25.4 * dpi).round() as i64)
        .clamp(0, i64::from(destination_width)) as u32;
    let y1 = (((target.y + target.height) / 25.4 * dpi).round() as i64)
        .clamp(0, i64::from(destination_height)) as u32;
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let target_width = f64::from(x1 - x0);
    let target_height = f64::from(y1 - y0);
    let image_width = f64::from(image.width);
    let image_height = f64::from(image.height);
    let scale = (target_width / image_width).max(target_height / image_height);
    let draw_width = image_width * scale;
    let draw_height = image_height * scale;
    let offset_x = (draw_width - target_width) * 0.5;
    let offset_y = (draw_height - target_height) * 0.5;
    let source_pixels = image.rgba.as_raw();

    for y in y0..y1 {
        let source_y = ((f64::from(y - y0) + offset_y) / scale)
            .floor()
            .clamp(0.0, image_height - 1.0) as u32;
        for x in x0..x1 {
            let source_x = ((f64::from(x - x0) + offset_x) / scale)
                .floor()
                .clamp(0.0, image_width - 1.0) as u32;
            let source_index = ((source_y as usize * image.width as usize) + source_x as usize) * 4;
            let alpha = f64::from(source_pixels[source_index + 3]) / 255.0;
            if alpha <= 0.0 {
                continue;
            }
            let destination_index = ((y as usize * destination_width as usize) + x as usize) * 3;
            for channel in 0..3 {
                let source = f64::from(source_pixels[source_index + channel]);
                let existing = f64::from(destination[destination_index + channel]);
                destination[destination_index + channel] =
                    (source * alpha + existing * (1.0 - alpha)).round() as u8;
            }
        }
    }
}

struct TextBitmap {
    width: u32,
    height: u32,
    coverage: Vec<f32>,
}

fn rasterize_text(text: &str, pixel_size: f64) -> Result<TextBitmap> {
    let font = FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT)
        .context("Could not parse the bundled Ubuntu Light font")?;
    let scale = PxScale::from(pixel_size.max(1.0) as f32);
    let scaled = font.as_scaled(scale);
    let ascent = scaled.ascent();
    let descent = scaled.descent();
    let line_height = (ascent - descent).max(1.0);
    let mut advance = 0.0f32;
    for character in text.chars() {
        advance += scaled.h_advance(font.glyph_id(character));
    }
    let width = (advance.ceil() as u32).saturating_add(2).max(1);
    let height = (line_height.ceil() as u32).saturating_add(2).max(1);
    let mut coverage = vec![0.0f32; width as usize * height as usize];
    let mut caret = 1.0f32;
    for character in text.chars() {
        let glyph_id = font.glyph_id(character);
        let glyph = glyph_id.with_scale_and_position(scale, point(caret, ascent + 1.0));
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            outlined.draw(|x, y, value| {
                let px = x as i32 + bounds.min.x as i32;
                let py = y as i32 + bounds.min.y as i32;
                if px >= 0 && py >= 0 && (px as u32) < width && (py as u32) < height {
                    let index = py as usize * width as usize + px as usize;
                    coverage[index] = coverage[index].max(value.clamp(0.0, 1.0));
                }
            });
        }
        caret += scaled.h_advance(glyph_id);
    }
    Ok(TextBitmap {
        width,
        height,
        coverage,
    })
}

fn draw_spine_text(
    destination: &mut [u8],
    destination_width: u32,
    destination_height: u32,
    geometry: &CoverGeometry,
    style: &SpineTextStyle,
    dpi: f64,
) -> Result<()> {
    let panel = geometry.spine_panel;
    let panel_width_px = (panel.width / 25.4 * dpi).round().max(1.0);
    let panel_height_px = (panel.height / 25.4 * dpi).round().max(1.0);
    let padding_px = (style.padding_mm / 25.4 * dpi).max(0.0);
    // Spine text needs almost all of the narrow spine width; padding applies
    // along the spine (top/bottom), not across it.
    let available_width = (panel_width_px * 0.92).max(1.0);
    let available_height = (panel_height_px - padding_px * 2.0).max(1.0);
    let mut font_px = (style.size_mm / 25.4 * dpi).max(1.0);
    let mut bitmap = rasterize_text(style.text.trim(), font_px)?;
    let mut fit = (available_width / f64::from(bitmap.height))
        .min(available_height / f64::from(bitmap.width))
        .min(1.0);
    if fit < 1.0 {
        font_px *= fit;
        bitmap = rasterize_text(style.text.trim(), font_px)?;
        fit = (available_width / f64::from(bitmap.height))
            .min(available_height / f64::from(bitmap.width))
            .min(1.0);
    }
    let rotated_width = ((f64::from(bitmap.height) * fit).round() as u32).max(1);
    let rotated_height = ((f64::from(bitmap.width) * fit).round() as u32).max(1);
    let panel_x = (panel.x / 25.4 * dpi).round() as i64;
    let panel_y = (panel.y / 25.4 * dpi).round() as i64;
    let panel_w = (panel.width / 25.4 * dpi).round() as u32;
    let panel_h = (panel.height / 25.4 * dpi).round() as u32;
    let x = panel_x + ((panel_w.saturating_sub(rotated_width)) / 2) as i64;
    let y = match style.alignment {
        SpineTextAlign::Start => panel_y + padding_px.round() as i64,
        SpineTextAlign::Center => panel_y + ((panel_h.saturating_sub(rotated_height)) / 2) as i64,
        SpineTextAlign::End => {
            panel_y + panel_h as i64 - padding_px.round() as i64 - rotated_height as i64
        }
    };
    let color = style.color;
    for rotated_y in 0..rotated_height {
        for rotated_x in 0..rotated_width {
            let source_x = match style.direction {
                SpineTextDirection::BottomToTop => {
                    ((f64::from(rotated_height - 1 - rotated_y) / fit)
                        .floor()
                        .clamp(0.0, f64::from(bitmap.width - 1))) as u32
                }
                SpineTextDirection::TopToBottom => {
                    ((f64::from(rotated_y) / fit)
                        .floor()
                        .clamp(0.0, f64::from(bitmap.width - 1))) as u32
                }
            };
            let source_y = match style.direction {
                SpineTextDirection::BottomToTop => {
                    ((f64::from(rotated_x) / fit)
                        .floor()
                        .clamp(0.0, f64::from(bitmap.height - 1))) as u32
                }
                SpineTextDirection::TopToBottom => {
                    ((f64::from(bitmap.height - 1 - rotated_x) / fit)
                        .floor()
                        .clamp(0.0, f64::from(bitmap.height - 1))) as u32
                }
            };
            let coverage =
                bitmap.coverage[source_y as usize * bitmap.width as usize + source_x as usize];
            if coverage <= 0.0 {
                continue;
            }
            let px = x + i64::from(rotated_x);
            let py = y + i64::from(rotated_y);
            if px < 0
                || py < 0
                || px >= i64::from(destination_width)
                || py >= i64::from(destination_height)
            {
                continue;
            }
            let index = ((py as usize * destination_width as usize) + px as usize) * 3;
            for channel in 0..3 {
                let existing = f64::from(destination[index + channel]);
                destination[index + channel] = (f64::from(color[channel]) * f64::from(coverage)
                    + existing * (1.0 - f64::from(coverage)))
                .round() as u8;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cover_calc::{CoverSettings, CoverStyle};

    fn geometry() -> CoverGeometry {
        CoverSettings {
            style: CoverStyle::Softcover,
            trim_width_mm: 100.0,
            trim_height_mm: 150.0,
            sheet_count: 100,
            swell_percent: 0.0,
            softcover_bleed: false,
            ..CoverSettings::default()
        }
        .build_geometry()
        .expect("geometry")
    }

    #[test]
    fn image_dimension_guard_rejects_empty_and_oversized_art() {
        let path = PathBuf::from("art.png");
        assert!(validate_image_dimensions(0, 10, &path).is_err());
        assert!(validate_image_dimensions(10, 0, &path).is_err());
        assert!(validate_image_dimensions(100_000, 10, &path).is_err());
        assert!(validate_image_dimensions(100_000, 100_000, &path).is_err());
        assert!(validate_image_dimensions(1000, 1000, &path).is_ok());
    }

    #[test]
    fn decoded_image_thumbnail_preserves_aspect() {
        let image = DecodedImage::new(PathBuf::from("test.png"), 40, 20, vec![255; 40 * 20 * 4]);
        let (width, height, rgba) = image.thumbnail_rgba(10);
        assert_eq!((width, height), (10, 5));
        assert_eq!(rgba.len(), 10 * 5 * 4);
    }

    #[test]
    fn raster_is_exactly_300_dpi_and_starts_with_background() {
        let geometry = geometry();
        let artwork = CoverArtwork {
            background: [239, 236, 227],
            ..CoverArtwork::default()
        };
        let raster = render_cover_raster(&geometry, &artwork, 300.0).expect("raster");
        let expected_width = (geometry.full_width_mm / 25.4 * 300.0).round() as u32;
        let expected_height = (geometry.full_height_mm / 25.4 * 300.0).round() as u32;
        assert_eq!(
            (raster.width, raster.height),
            (expected_width, expected_height)
        );
        assert_eq!(raster.pixel(0, 0), [239, 236, 227]);
    }

    #[test]
    fn solid_front_image_is_composited_in_the_front_panel() {
        let geometry = geometry();
        let front = Arc::new(DecodedImage::new(
            PathBuf::from("front.png"),
            1,
            1,
            vec![255, 0, 0, 255],
        ));
        let artwork = CoverArtwork {
            front: Some(front),
            background: [255, 255, 255],
            ..CoverArtwork::default()
        };
        let raster = render_cover_raster(&geometry, &artwork, 72.0).expect("raster");
        let panel = geometry.front_panel;
        let x = ((panel.x + panel.width * 0.5) / 25.4 * 72.0).round() as u32;
        let y = ((panel.y + panel.height * 0.5) / 25.4 * 72.0).round() as u32;
        assert_eq!(raster.pixel(x, y), [255, 0, 0]);
        assert_eq!(raster.pixel(2, 2), [255, 255, 255]);
    }

    #[test]
    fn spine_title_draws_rotated_pixels() {
        let geometry = geometry();
        let artwork = CoverArtwork {
            background: [255, 255, 255],
            spine_text: SpineTextStyle {
                text: "TITLE".to_string(),
                size_mm: 4.0,
                color: [0, 0, 0],
                ..SpineTextStyle::default()
            },
            ..CoverArtwork::default()
        };
        let raster = render_cover_raster(&geometry, &artwork, 150.0).expect("raster");
        let panel = geometry.spine_panel;
        let x0 = (panel.x / 25.4 * 150.0).round() as u32;
        let x1 = ((panel.x + panel.width) / 25.4 * 150.0).round() as u32;
        let y0 = (panel.y / 25.4 * 150.0).round() as u32;
        let y1 = ((panel.y + panel.height) / 25.4 * 150.0).round() as u32;
        let dark = (y0..y1).any(|y| (x0..x1).any(|x| raster.pixel(x, y) != [255, 255, 255]));
        assert!(dark, "spine title should draw within the spine panel");
    }

    #[test]
    fn jpeg_exif_orientation_is_applied() {
        use image::ImageEncoder;

        let mut bytes = Vec::new();
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90);
        // Minimal big-endian TIFF/Exif block with Orientation = 6 (rotate 90°).
        let exif = vec![
            0x4d, 0x4d, 0x00, 0x2a, 0x00, 0x00, 0x00, 0x08, // TIFF header
            0x00, 0x01, // one IFD entry
            0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x06, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, // next IFD
        ];
        encoder.set_exif_metadata(exif).expect("set EXIF");
        let pixels = vec![180u8; 7 * 9 * 3];
        encoder
            .write_image(&pixels, 7, 9, image::ExtendedColorType::Rgb8)
            .expect("encode JPEG");
        let path = std::env::temp_dir().join("folio-cover-oriented.jpg");
        std::fs::write(&path, bytes).expect("write JPEG");
        let image = load_cover_image(&path).expect("decode oriented JPEG");
        assert_eq!((image.width, image.height), (9, 7));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn png_and_jpeg_decode_through_the_image_pipeline() {
        let source = image::RgbaImage::from_pixel(9, 7, image::Rgba([20, 120, 220, 255]));
        let directory = std::env::temp_dir();
        let png_path = directory.join("folio-cover-decode.png");
        let jpeg_path = directory.join("folio-cover-decode.jpg");
        image::DynamicImage::ImageRgba8(source.clone())
            .save_with_format(&png_path, image::ImageFormat::Png)
            .expect("write PNG");
        image::DynamicImage::ImageRgba8(source)
            .save_with_format(&jpeg_path, image::ImageFormat::Jpeg)
            .expect("write JPEG");
        let png = load_cover_image(&png_path).expect("decode PNG");
        let jpeg = load_cover_image(&jpeg_path).expect("decode JPEG");
        assert_eq!((png.width, png.height), (9, 7));
        assert_eq!((jpeg.width, jpeg.height), (9, 7));
        let _ = std::fs::remove_file(png_path);
        let _ = std::fs::remove_file(jpeg_path);
    }

    #[test]
    fn jxl_fixture_decodes_through_jxl_oxide() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny.jxl");
        let image = load_cover_image(&path).expect("decode JXL fixture");
        assert_eq!((image.width, image.height), (16, 12));
        assert_eq!(image.rgba.as_raw().len(), 16 * 12 * 4);
        assert!(
            image.rgba.as_raw()[0] > 150,
            "red fixture should decode to red pixels"
        );
    }

    #[test]
    fn invalid_jxl_path_is_reported() {
        let path = std::env::temp_dir().join("folio-fold-not-an-image.jxl");
        std::fs::write(&path, b"not a jxl file").expect("write temp file");
        assert!(load_cover_image(&path).is_err());
        let _ = std::fs::remove_file(path);
    }
}
