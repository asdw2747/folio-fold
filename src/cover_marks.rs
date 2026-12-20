//! Trim, score, and hinge marks for the Cover & Case Studio.
//!
//! Marks are generated in local cover millimetres before the print exporter
//! applies any placement rotation. The preview and the PDF writer both consume
//! these same segments so the marks stay aligned with the printed cover.

use crate::cover_calc::{CoverGeometry, CoverSettings, CoverStyle, PointMm, RectMm};

pub const MARK_INSET_MM: f64 = 1.5;
pub const MARK_LENGTH_MM: f64 = 5.0;
pub const CENTER_TICK_LENGTH_MM: f64 = 3.0;
/// Smallest inset used when a sheet margin is too tight for the normal inset.
pub const MIN_ADAPTIVE_INSET_MM: f64 = 0.4;
/// If less than this much white margin is available on an edge, skip marks there.
pub const MIN_MARK_MARGIN_MM: f64 = 1.0;
/// Export warnings are shown when any margin is tighter than this.
pub const TIGHT_MARGIN_WARNING_MM: f64 = 3.0;
/// White margin needed around the full cover when printing at cover size.
pub const MARK_MARGIN_MM: f64 = MARK_INSET_MM + MARK_LENGTH_MM;
pub const MARK_STROKE_PT: f64 = 0.25;
pub const MARK_COLOR_RGB: [u8; 3] = [34, 34, 34];

/// Available white margin around the full cover, in local cover coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkMargins {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

impl MarkMargins {
    pub const fn new(top: f64, right: f64, bottom: f64, left: f64) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    pub const fn uniform(margin: f64) -> Self {
        Self::new(margin, margin, margin, margin)
    }

    pub fn min_margin(self) -> f64 {
        self.top.min(self.right).min(self.bottom).min(self.left)
    }
}

impl Default for MarkMargins {
    fn default() -> Self {
        Self::uniform(MARK_MARGIN_MM)
    }
}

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
    mark_segments_with_margins(geometry, settings, MarkMargins::default())
}

/// Generate marks clamped to the white margin available around each edge of
/// the cover. The margin values are measured outward from the full cover box.
pub fn mark_segments_with_margins(
    geometry: &CoverGeometry,
    settings: &CoverSettings,
    margins: MarkMargins,
) -> Vec<MarkSegment> {
    if !settings.include_trim_marks {
        return Vec::new();
    }
    let margins = MarkMargins::new(
        sanitize_margin(margins.top),
        sanitize_margin(margins.right),
        sanitize_margin(margins.bottom),
        sanitize_margin(margins.left),
    );
    match geometry.style {
        CoverStyle::Softcover => softcover_marks(geometry, margins),
        CoverStyle::Hardcover => hardcover_marks(geometry, margins),
    }
}

fn sanitize_margin(margin: f64) -> f64 {
    if margin.is_nan() || margin <= 0.0 {
        0.0
    } else {
        margin
    }
}

/// Outward span `(start, end)` from the full-cover boundary for one edge.
fn edge_span(available: f64, length: f64) -> Option<(f64, f64)> {
    if available < MIN_MARK_MARGIN_MM {
        return None;
    }
    if available < MARK_INSET_MM + 1.0 {
        let start = MIN_ADAPTIVE_INSET_MM.min(available * 0.5);
        (available > start).then_some((start, available))
    } else {
        let start = MARK_INSET_MM;
        let end = (MARK_INSET_MM + length).min(available);
        (end > start).then_some((start, end))
    }
}

#[derive(Clone, Copy)]
struct EdgeSpans {
    top: Option<(f64, f64)>,
    right: Option<(f64, f64)>,
    bottom: Option<(f64, f64)>,
    left: Option<(f64, f64)>,
}

impl EdgeSpans {
    fn new(margins: MarkMargins, length: f64) -> Self {
        Self {
            top: edge_span(margins.top, length),
            right: edge_span(margins.right, length),
            bottom: edge_span(margins.bottom, length),
            left: edge_span(margins.left, length),
        }
    }
}

fn softcover_marks(geometry: &CoverGeometry, margins: MarkMargins) -> Vec<MarkSegment> {
    let bleed = geometry.bleed_mm.max(0.0);
    let full_width = geometry.full_width_mm;
    let full_height = geometry.full_height_mm;
    let trim_x0 = bleed;
    let trim_y0 = bleed;
    let trim_x1 = full_width - bleed;
    let trim_y1 = full_height - bleed;
    let spine_x0 = bleed + geometry.trim_width_mm;
    let spine_x1 = spine_x0 + geometry.spine_width_mm;

    let mut marks = corner_pairs(
        trim_x0,
        trim_y0,
        trim_x1,
        trim_y1,
        full_width,
        full_height,
        EdgeSpans::new(margins, MARK_LENGTH_MM),
    );

    let top = edge_span(margins.top, MARK_LENGTH_MM);
    let bottom = edge_span(margins.bottom, MARK_LENGTH_MM);
    for x in [spine_x0, spine_x1] {
        if let Some((start, end)) = top {
            marks.push(MarkSegment::vertical(x, -end, -start));
        }
        if let Some((start, end)) = bottom {
            marks.push(MarkSegment::vertical(
                x,
                full_height + start,
                full_height + end,
            ));
        }
    }
    let center_x = (spine_x0 + spine_x1) * 0.5;
    if let Some((start, end)) = edge_span(margins.top, CENTER_TICK_LENGTH_MM) {
        marks.push(MarkSegment::vertical(center_x, -end, -start));
    }
    if let Some((start, end)) = edge_span(margins.bottom, CENTER_TICK_LENGTH_MM) {
        marks.push(MarkSegment::vertical(
            center_x,
            full_height + start,
            full_height + end,
        ));
    }
    marks
}

fn hardcover_marks(geometry: &CoverGeometry, margins: MarkMargins) -> Vec<MarkSegment> {
    let full_width = geometry.full_width_mm;
    let full_height = geometry.full_height_mm;
    let spans = EdgeSpans::new(margins, MARK_LENGTH_MM);
    let mut marks = corner_pairs(
        0.0,
        0.0,
        full_width,
        full_height,
        full_width,
        full_height,
        spans,
    );

    let top = edge_span(margins.top, MARK_LENGTH_MM);
    let bottom = edge_span(margins.bottom, MARK_LENGTH_MM);
    let mut hinge_x = Vec::new();
    for line in &geometry.hinge_lines {
        push_unique_x(&mut hinge_x, line.a.x);
    }
    if let Some(strip) = geometry.spine_strip {
        push_unique_x(&mut hinge_x, strip.x);
        push_unique_x(&mut hinge_x, strip.right());
    }
    for x in hinge_x {
        if let Some((start, end)) = top {
            marks.push(MarkSegment::vertical(x, -end, -start));
        }
        if let Some((start, end)) = bottom {
            marks.push(MarkSegment::vertical(
                x,
                full_height + start,
                full_height + end,
            ));
        }
    }

    let offset = geometry.board_thickness_mm * 1.5;
    if offset > 0.0 {
        for board in &geometry.boards {
            marks.extend(board_miter_guides(*board, offset));
        }
    }
    marks
}

fn corner_pairs(
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    full_width: f64,
    full_height: f64,
    spans: EdgeSpans,
) -> Vec<MarkSegment> {
    let mut marks = Vec::with_capacity(8);
    if let Some((start, end)) = spans.left {
        for y in [y0, y1] {
            marks.push(MarkSegment::horizontal(y, -end, -start));
        }
    }
    if let Some((start, end)) = spans.right {
        for y in [y0, y1] {
            marks.push(MarkSegment::horizontal(
                y,
                full_width + start,
                full_width + end,
            ));
        }
    }
    if let Some((start, end)) = spans.top {
        for x in [x0, x1] {
            marks.push(MarkSegment::vertical(x, -end, -start));
        }
    }
    if let Some((start, end)) = spans.bottom {
        for x in [x0, x1] {
            marks.push(MarkSegment::vertical(
                x,
                full_height + start,
                full_height + end,
            ));
        }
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

    #[test]
    fn adaptive_edge_spans_clamp_to_available_margins() {
        let close =
            |actual: Option<(f64, f64)>, expected: Option<(f64, f64)>| match (actual, expected) {
                (Some(actual), Some(expected)) => {
                    assert!((actual.0 - expected.0).abs() < 1e-9);
                    assert!((actual.1 - expected.1).abs() < 1e-9);
                }
                (None, None) => {}
                _ => panic!("expected {expected:?}, got {actual:?}"),
            };
        close(edge_span(0.0, MARK_LENGTH_MM), None);
        close(edge_span(0.99, MARK_LENGTH_MM), None);
        close(edge_span(1.0, MARK_LENGTH_MM), Some((0.4, 1.0)));
        close(edge_span(2.49, MARK_LENGTH_MM), Some((0.4, 2.49)));
        close(edge_span(2.5, MARK_LENGTH_MM), Some((1.5, 2.5)));
        close(edge_span(4.0, MARK_LENGTH_MM), Some((1.5, 4.0)));
        close(edge_span(MARK_MARGIN_MM, MARK_LENGTH_MM), Some((1.5, 6.5)));
        close(edge_span(20.0, MARK_LENGTH_MM), Some((1.5, 6.5)));
        close(edge_span(2.0, CENTER_TICK_LENGTH_MM), Some((0.4, 2.0)));
        close(edge_span(20.0, CENTER_TICK_LENGTH_MM), Some((1.5, 4.5)));
    }

    #[test]
    fn adaptive_margins_shorten_hide_and_keep_marks_per_edge() {
        let (geometry, settings) = softcover();
        let margins = MarkMargins::new(2.0, 1.2, 0.8, 3.0);
        let marks = mark_segments_with_margins(&geometry, &settings, margins);
        // Left edge has normal length clipped to 3.0, right edge is shortened
        // to 0.4-1.2, top edge is shortened to 0.4-2.0, bottom edge is hidden.
        assert_eq!(marks.len(), 9);
        assert!(marks
            .iter()
            .all(|mark| mark.a.y >= -2.0 && mark.b.y >= -2.0));
        assert!(marks
            .iter()
            .all(|mark| mark.a.y <= geometry.full_height_mm + 1e-9
                && mark.b.y <= geometry.full_height_mm + 1e-9));
        assert!(marks.iter().any(|mark| {
            (mark.a.y - 3.0).abs() < 1e-9
                && (mark.b.y - 3.0).abs() < 1e-9
                && (mark.a.x + 3.0).abs() < 1e-9
                && (mark.b.x + 1.5).abs() < 1e-9
        }));
        assert!(marks.iter().any(|mark| {
            (mark.a.y - 3.0).abs() < 1e-9
                && (mark.a.x - (geometry.full_width_mm + 0.4)).abs() < 1e-9
                && (mark.b.x - (geometry.full_width_mm + 1.2)).abs() < 1e-9
        }));
        assert!(marks.iter().any(|mark| {
            (mark.a.x - 3.0).abs() < 1e-9
                && (mark.a.y + 2.0).abs() < 1e-9
                && (mark.b.y + 0.4).abs() < 1e-9
        }));

        let full =
            mark_segments_with_margins(&geometry, &settings, MarkMargins::uniform(MARK_MARGIN_MM));
        assert_eq!(full.len(), 14);
        assert!(full.iter().all(|mark| {
            mark.a.x >= -MARK_MARGIN_MM - 1e-9
                && mark.a.x <= geometry.full_width_mm + MARK_MARGIN_MM + 1e-9
                && mark.a.y >= -MARK_MARGIN_MM - 1e-9
                && mark.a.y <= geometry.full_height_mm + MARK_MARGIN_MM + 1e-9
                && mark.b.x >= -MARK_MARGIN_MM - 1e-9
                && mark.b.x <= geometry.full_width_mm + MARK_MARGIN_MM + 1e-9
                && mark.b.y >= -MARK_MARGIN_MM - 1e-9
                && mark.b.y <= geometry.full_height_mm + MARK_MARGIN_MM + 1e-9
        }));
    }

    #[test]
    fn adaptive_margins_keep_hardcover_miters_and_clamp_hinges() {
        let (geometry, settings) = hardcover();
        let margins = MarkMargins::new(2.0, 1.1, 0.8, 4.0);
        let marks = mark_segments_with_margins(&geometry, &settings, margins);
        // 8 board miter guides stay inside the turn-in regardless of margins.
        let miters = marks
            .iter()
            .filter(|mark| (mark.a.y - mark.b.y).abs() > 1e-9 && (mark.a.x - mark.b.x).abs() > 1e-9)
            .count();
        assert_eq!(miters, 8);
        assert!(marks.iter().all(|mark| mark.a.y >= -2.0 - 1e-9));
        assert!(marks.iter().all(|mark| {
            mark.a.y <= geometry.full_height_mm + 0.8 + 1e-9
                && mark.b.y <= geometry.full_height_mm + 0.8 + 1e-9
        }));
        assert!(marks.iter().any(|mark| {
            (mark.a.x - (geometry.full_width_mm + 0.4)).abs() < 1e-9
                && (mark.b.x - (geometry.full_width_mm + 1.1)).abs() < 1e-9
        }));
    }
}
