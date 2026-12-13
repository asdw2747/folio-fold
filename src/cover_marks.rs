//! Trim, score, and hinge marks for the Cover & Case Studio.
//!
//! Marks are generated in local cover millimetres before the print exporter
//! applies any placement rotation. The preview and the PDF writer both consume
//! these same segments so the marks stay aligned with the printed cover.

use crate::cover_calc::{CoverGeometry, CoverSettings, CoverStyle, PointMm, RectMm};

pub const MARK_INSET_MM: f64 = 1.5;
pub const MARK_LENGTH_MM: f64 = 5.0;
pub const CENTER_TICK_LENGTH_MM: f64 = 3.0;
/// White margin needed around the full cover when printing at cover size.
pub const MARK_MARGIN_MM: f64 = MARK_INSET_MM + MARK_LENGTH_MM;
pub const MARK_STROKE_PT: f64 = 0.25;
pub const MARK_COLOR_RGB: [u8; 3] = [34, 34, 34];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkSegment {
    pub a: PointMm,
    pub b: PointMm,
}

impl MarkSegment {
    pub const fn new(a: PointMm, b: PointMm) -> Self {
        Self { a, b }
    }

    pub const fn horizontal(y: f64, x0: f64, x1: f64) -> Self {
        Self::new(PointMm::new(x0, y), PointMm::new(x1, y))
    }

    pub const fn vertical(x: f64, y0: f64, y1: f64) -> Self {
        Self::new(PointMm::new(x, y0), PointMm::new(x, y1))
    }
}

pub fn mark_segments(geometry: &CoverGeometry, settings: &CoverSettings) -> Vec<MarkSegment> {
    if !settings.include_trim_marks {
        return Vec::new();
    }
    match geometry.style {
        CoverStyle::Softcover => softcover_marks(geometry, settings),
        CoverStyle::Hardcover => hardcover_marks(geometry),
    }
}

fn softcover_marks(geometry: &CoverGeometry, settings: &CoverSettings) -> Vec<MarkSegment> {
    let bleed = geometry.bleed_mm.max(0.0);
    let trim_x0 = bleed;
    let trim_y0 = bleed;
    let trim_x1 = bleed + geometry.trim_width_mm * 2.0 + geometry.spine_width_mm;
    let trim_y1 = bleed + geometry.trim_height_mm;
    let spine_x0 = bleed + geometry.trim_width_mm;
    let spine_x1 = spine_x0 + geometry.spine_width_mm;

    let mut marks = corner_pairs(trim_x0, trim_y0, trim_x1, trim_y1, bleed);
    let gap_in = bleed + MARK_INSET_MM;
    let gap_out = gap_in + MARK_LENGTH_MM;
    for x in [spine_x0, spine_x1] {
        marks.push(MarkSegment::vertical(
            x,
            trim_y0 - gap_out,
            trim_y0 - gap_in,
        ));
        marks.push(MarkSegment::vertical(
            x,
            trim_y1 + gap_in,
            trim_y1 + gap_out,
        ));
    }
    let center_x = (spine_x0 + spine_x1) * 0.5;
    let center_out = gap_in + CENTER_TICK_LENGTH_MM;
    marks.push(MarkSegment::vertical(
        center_x,
        trim_y0 - center_out,
        trim_y0 - gap_in,
    ));
    marks.push(MarkSegment::vertical(
        center_x,
        trim_y1 + gap_in,
        trim_y1 + center_out,
    ));
    let _ = settings;
    marks
}

fn hardcover_marks(geometry: &CoverGeometry) -> Vec<MarkSegment> {
    let outer_x0 = 0.0;
    let outer_y0 = 0.0;
    let outer_x1 = geometry.full_width_mm;
    let outer_y1 = geometry.full_height_mm;
    let mut marks = corner_pairs(outer_x0, outer_y0, outer_x1, outer_y1, 0.0);

    let gap_in = MARK_INSET_MM;
    let gap_out = gap_in + MARK_LENGTH_MM;
    let mut hinge_x = Vec::new();
    for line in &geometry.hinge_lines {
        push_unique_x(&mut hinge_x, line.a.x);
    }
    if let Some(strip) = geometry.spine_strip {
        push_unique_x(&mut hinge_x, strip.x);
        push_unique_x(&mut hinge_x, strip.right());
    }
    for x in hinge_x {
        marks.push(MarkSegment::vertical(
            x,
            outer_y0 - gap_out,
            outer_y0 - gap_in,
        ));
        marks.push(MarkSegment::vertical(
            x,
            outer_y1 + gap_in,
            outer_y1 + gap_out,
        ));
    }

    let offset = geometry.board_thickness_mm * 1.5;
    if offset > 0.0 {
        for board in &geometry.boards {
            marks.extend(board_miter_guides(*board, offset));
        }
    }
    marks
}

fn corner_pairs(x0: f64, y0: f64, x1: f64, y1: f64, bleed: f64) -> Vec<MarkSegment> {
    let gap_in = bleed + MARK_INSET_MM;
    let gap_out = gap_in + MARK_LENGTH_MM;
    let mut marks = Vec::with_capacity(8);
    for (x, y, dx, dy) in [
        (x0, y0, -1.0, -1.0),
        (x1, y0, 1.0, -1.0),
        (x1, y1, 1.0, 1.0),
        (x0, y1, -1.0, 1.0),
    ] {
        marks.push(MarkSegment::horizontal(
            y,
            x + dx * gap_out,
            x + dx * gap_in,
        ));
        marks.push(MarkSegment::vertical(x, y + dy * gap_out, y + dy * gap_in));
    }
    marks
}

fn board_miter_guides(board: RectMm, offset: f64) -> Vec<MarkSegment> {
    let center = board.center();
    let mut marks = Vec::with_capacity(4);
    for (x, y) in [
        (board.x, board.y),
        (board.right(), board.y),
        (board.right(), board.bottom()),
        (board.x, board.bottom()),
    ] {
        let dx = if x < center.x { -1.0 } else { 1.0 };
        let dy = if y < center.y { -1.0 } else { 1.0 };
        marks.push(MarkSegment::new(
            PointMm::new(x + dx * offset, y),
            PointMm::new(x, y + dy * offset),
        ));
    }
    marks
}

fn push_unique_x(values: &mut Vec<f64>, x: f64) {
    if x.is_finite() && !values.iter().any(|value| (*value - x).abs() < 0.01) {
        values.push(x);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cover_calc::{BoardPreset, CoverSettings, CoverStyle};

    fn softcover() -> (CoverGeometry, CoverSettings) {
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
        let geometry = settings.build_geometry().expect("softcover geometry");
        (geometry, settings)
    }

    fn hardcover() -> (CoverGeometry, CoverSettings) {
        let settings = CoverSettings {
            style: CoverStyle::Hardcover,
            trim_width_mm: 148.0,
            trim_height_mm: 210.0,
            sheet_count: 120,
            swell_percent: 0.0,
            board: BoardPreset::Pt60,
            ..CoverSettings::default()
        };
        let geometry = settings.build_geometry().expect("hardcover geometry");
        (geometry, settings)
    }

    #[test]
    fn softcover_marks_stay_outside_the_bleed_box() {
        let (geometry, settings) = softcover();
        let marks = mark_segments(&geometry, &settings);
        assert_eq!(marks.len(), 14);
        for mark in marks {
            let a_outside = mark.a.x <= 0.0
                || mark.a.x >= geometry.full_width_mm
                || mark.a.y <= 0.0
                || mark.a.y >= geometry.full_height_mm;
            let b_outside = mark.b.x <= 0.0
                || mark.b.x >= geometry.full_width_mm
                || mark.b.y <= 0.0
                || mark.b.y >= geometry.full_height_mm;
            assert!(
                a_outside || b_outside,
                "mark entered printed bleed: {mark:?}"
            );
        }
    }

    #[test]
    fn hardcover_marks_cover_turn_in_hinges_and_miters() {
        let (geometry, settings) = hardcover();
        let marks = mark_segments(&geometry, &settings);
        // 8 turn-in corner ticks, 8 hinge/spine ticks, 8 board miter guides.
        assert_eq!(marks.len(), 24);
        assert!(geometry
            .boards
            .iter()
            .all(|board| board.x >= 0.0 && board.right() <= geometry.full_width_mm));
    }

    #[test]
    fn marks_can_be_disabled() {
        let (geometry, mut settings) = softcover();
        settings.include_trim_marks = false;
        assert!(mark_segments(&geometry, &settings).is_empty());
    }
}
