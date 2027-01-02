//! Floating exclusion-zone geometry: which zones a line intersects, how much
//! width they leave it, and where it must drop to when they leave too little.
//!
//! A line `[top, bottom)` misses a zone when `bottom <= topY` or
//! `top >= bottomY`. Margins from several intersecting zones take the maximum
//! per side rather than accumulating. A zone carrying non-empty `segments`
//! describes the line's usable strips instead of a side margin; overlapping
//! segment lists intersect strip by strip, and the strips are finally clipped
//! to the room the side margins leave, so the two kinds of zone compose. A
//! `fullWidthBlock` zone short-circuits to a single zero-width strip, leaving
//! no usable room, which is what pushes an overlapping line below the band.

use super::input::{FloatSegmentIn, FloatZoneIn};

/// Below this much room beside a float, a line drops past the obstruction
/// instead of wrapping into the gap.
pub(super) const MIN_WRAP_SEGMENT_WIDTH: f32 = 24.0;

/// Zone-resolved context for one line probe.
pub(super) struct LineMargins {
    pub left: f32,
    pub right: f32,
    /// Usable strips, already clipped to the side margins, when any zone
    /// covering the line carries them.
    pub segments: Option<Vec<FloatSegmentIn>>,
}

impl LineMargins {
    /// The first usable strip, or the left margin when there are none.
    pub(super) fn text_left(&self) -> f32 {
        match self.segments.as_deref().and_then(<[_]>::first) {
            Some(first) => first.left_offset,
            None => self.left,
        }
    }
}

/// Resolves margins for a half-open absolute line interval. `base_width` is
/// the line's unobstructed width, which the resolved strips are clipped to.
pub(super) fn floating_margins(
    line_y: f32,
    line_height: f32,
    zones: &[FloatZoneIn],
    paragraph_y_offset: f32,
    base_width: f32,
) -> LineMargins {
    let mut left = 0.0f32;
    let mut right = 0.0f32;
    let mut segments: Option<Vec<FloatSegmentIn>> = None;

    let line_top = paragraph_y_offset + line_y;
    let line_bottom = line_top + line_height;

    for zone in zones {
        if line_bottom <= zone.top_y || line_top >= zone.bottom_y {
            continue;
        }
        if zone.full_width_block {
            // A zero-width segment pushes the line below a full-width band.
            return LineMargins {
                left: 0.0,
                right: 0.0,
                segments: Some(vec![FloatSegmentIn {
                    left_offset: 0.0,
                    available_width: 0.0,
                }]),
            };
        }
        // A tight/through contour resolves per line: the polygon's slice
        // over this line's Y interval, not its bounding rectangle.
        if let Some(points) = zone.polygon.as_deref().filter(|pts| pts.len() >= 3) {
            let points: Vec<(f32, f32)> = points.iter().map(|pt| (pt.x, pt.y)).collect();
            let strips = polygon_line_segments(
                &points,
                zone.polygon_dist_left,
                zone.polygon_dist_right,
                zone.wrap_text.as_deref(),
                line_top,
                line_bottom,
                base_width,
            );
            segments = Some(match segments {
                Some(acc) => intersect_segments(&acc, &strips),
                None => strips,
            });
            continue;
        }
        // Empty segment lists use the margin path.
        if let Some(zone_segments) = zone.segments.as_deref().filter(|s| !s.is_empty()) {
            segments = Some(match segments {
                Some(acc) => intersect_segments(&acc, zone_segments),
                None => zone_segments.to_vec(),
            });
            continue;
        }
        left = left.max(zone.left_margin);
        right = right.max(zone.right_margin);
    }

    if let Some(strips) = segments.as_mut() {
        *strips = intersect_segments(
            strips,
            &[FloatSegmentIn {
                left_offset: left,
                available_width: (base_width - left - right).max(0.0),
            }],
        );
    }

    LineMargins {
        left,
        right,
        segments,
    }
}

/// Resolves available width from segments or side margins.
pub(super) fn available_width(margins: &LineMargins, base_width: f32) -> f32 {
    match &margins.segments {
        Some(segments) => segments.iter().map(|s| s.available_width).sum(),
        None => base_width - margins.left - margins.right,
    }
}

/// First Y at or below `start_y` leaving at least `min_width` of room,
/// stepping zone bottom by zone bottom. The scan is bounded by the zone
/// count, so a pathological zone set cannot spin.
pub(super) fn find_clear_line_y(
    start_y: f32,
    line_height: f32,
    zones: &[FloatZoneIn],
    content_width: f32,
    min_width: f32,
) -> f32 {
    if zones.is_empty() {
        return start_y;
    }

    let mut y = start_y;
    for _ in 0..zones.len() + 2 {
        let margins = floating_margins(y, line_height, zones, 0.0, content_width);
        if available_width(&margins, content_width) >= min_width {
            return y;
        }

        let line_bottom = y + line_height;
        let mut next_y = f32::INFINITY;
        for zone in zones {
            if line_bottom <= zone.top_y || y >= zone.bottom_y {
                continue;
            }
            if zone.bottom_y > y && zone.bottom_y < next_y {
                next_y = zone.bottom_y;
            }
        }
        if !next_y.is_finite() || next_y <= y {
            return y;
        }
        y = next_y;
    }
    y
}

/// First Y at or below `start_y` clearing every `fullWidthBlock` band, stepping
/// band bottom by band bottom.
pub(super) fn clear_full_width_band_y(
    start_y: f32,
    line_height: f32,
    zones: &[FloatZoneIn],
) -> f32 {
    let mut y = start_y;
    for _ in 0..zones.len() {
        let mut next = y;
        for zone in zones {
            if zone.full_width_block
                && y + line_height > zone.top_y
                && y < zone.bottom_y
                && zone.bottom_y > next
            {
                next = zone.bottom_y;
            }
        }
        if next <= y {
            break;
        }
        y = next;
    }
    y
}

/// Usable strips beside a tight/through wrap polygon for one line.
///
/// `points` are pixel vertices (`x` from the content-area left edge, `y` in
/// the zone space); the polygon is closed implicitly. The excluded X
/// intervals are the polygon's slice over the whole line interval
/// `[line_top, line_bottom)` — a glyph must clear the contour for the full
/// line height, so diagonal edges exclude their widest reach within the
/// band — expanded by the wrap distances. A line in the distance band above
/// or below the polygon slices at the nearest polygon edge. The strips are
/// the complement within `[0, base_width]`, then `wrap_text` selects sides:
/// `left`/`right` keep only strips on that side of the contour, `largest`
/// keeps the widest strip, anything else keeps all (`bothSides`, including
/// strips inside a concave notch, which is what `through` adds over
/// `tight` at the OOXML level — both carry the same polygon here).
pub fn polygon_line_segments(
    points: &[(f32, f32)],
    dist_left: f32,
    dist_right: f32,
    wrap_text: Option<&str>,
    line_top: f32,
    line_bottom: f32,
    base_width: f32,
) -> Vec<FloatSegmentIn> {
    if points.len() < 3 || !(base_width > 0.0) {
        return vec![FloatSegmentIn {
            left_offset: 0.0,
            available_width: base_width.max(0.0),
        }];
    }
    let poly_top = points.iter().map(|pt| pt.1).fold(f32::INFINITY, f32::min);
    let poly_bottom = points
        .iter()
        .map(|pt| pt.1)
        .fold(f32::NEG_INFINITY, f32::max);
    // Clamp the line interval into the polygon's Y range so distance bands
    // above/below slice at the nearest edge instead of clearing entirely.
    let ya = line_top.clamp(poly_top, poly_bottom);
    let yb = line_bottom.clamp(poly_top, poly_bottom).max(ya);

    // Sub-bands between consecutive critical Y values (line ends and vertex
    // Y values inside them) contain no vertex, so each boundary edge spans
    // the whole sub-band and its X extremes sit at the sub-band ends.
    let mut critical = vec![ya, yb];
    for pt in points {
        if pt.1 > ya && pt.1 < yb {
            critical.push(pt.1);
        }
    }
    critical.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    critical.dedup_by(|a, b| (*a - *b).abs() < 1e-4);

    let edges: Vec<((f32, f32), (f32, f32))> = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| (*a, *b))
        .collect();
    // X of an edge at `y`, clamped to the edge's own Y range; a horizontal
    // edge reports its whole X span.
    let edge_x = |edge: ((f32, f32), (f32, f32)), y: f32| -> (f32, f32) {
        let ((x1, y1), (x2, y2)) = edge;
        if (y2 - y1).abs() < f32::EPSILON {
            return (x1.min(x2), x1.max(x2));
        }
        let t = ((y - y1) / (y2 - y1)).clamp(0.0, 1.0);
        let x = x1 + t * (x2 - x1);
        (x, x)
    };

    let mut excluded: Vec<(f32, f32)> = Vec::new();
    let bands: Vec<(f32, f32)> = if critical.len() < 2 {
        vec![(ya, yb)]
    } else {
        critical.windows(2).map(|w| (w[0], w[1])).collect()
    };
    for (band_top, band_bottom) in bands {
        // Pair crossings at the band middle (half-open edge rule); a band
        // pinned to the polygon's bottom edge samples just above it.
        let mut mid = (band_top + band_bottom) / 2.0;
        if mid >= poly_bottom {
            mid = poly_bottom - ((poly_bottom - poly_top) / 2.0).min(0.001).max(0.0);
        }
        if mid < poly_top {
            mid = poly_top;
        }
        let mut crossings: Vec<(f32, usize)> = Vec::new();
        for (index, &((x1, y1), (x2, y2))) in edges.iter().enumerate() {
            if (y1 <= mid && mid < y2) || (y2 <= mid && mid < y1) {
                let t = (mid - y1) / (y2 - y1);
                crossings.push((x1 + t * (x2 - x1), index));
            }
        }
        crossings.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for pair in crossings.chunks_exact(2) {
            let (left_mid, left_edge) = pair[0];
            let (right_mid, right_edge) = pair[1];
            let left = [band_top, band_bottom]
                .iter()
                .map(|&y| edge_x(edges[left_edge], y).0)
                .fold(left_mid, f32::min);
            let right = [band_top, band_bottom]
                .iter()
                .map(|&y| edge_x(edges[right_edge], y).1)
                .fold(right_mid, f32::max);
            excluded.push((left - dist_left.max(0.0), right + dist_right.max(0.0)));
        }
    }
    excluded.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut merged: Vec<(f32, f32)> = Vec::new();
    for interval in excluded {
        match merged.last_mut() {
            Some(last) if interval.0 <= last.1 => last.1 = last.1.max(interval.1),
            _ => merged.push(interval),
        }
    }

    let mut strips: Vec<FloatSegmentIn> = Vec::new();
    let mut cursor = 0.0f32;
    for &(start, end) in &merged {
        let start = start.clamp(0.0, base_width);
        if start > cursor {
            strips.push(FloatSegmentIn {
                left_offset: cursor,
                available_width: start - cursor,
            });
        }
        cursor = cursor.max(end.clamp(0.0, base_width));
    }
    if cursor < base_width {
        strips.push(FloatSegmentIn {
            left_offset: cursor,
            available_width: base_width - cursor,
        });
    }

    match wrap_text {
        Some("left") => match merged.first() {
            Some(&(start, _)) => strips
                .into_iter()
                .filter(|s| s.left_offset + s.available_width <= start + 1e-3)
                .collect(),
            None => strips,
        },
        Some("right") => match merged.last() {
            Some(&(_, end)) => strips
                .into_iter()
                .filter(|s| s.left_offset >= end - 1e-3)
                .collect(),
            None => strips,
        },
        Some("largest") => strips
            .into_iter()
            .max_by(|a, b| {
                a.available_width
                    .partial_cmp(&b.available_width)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .into_iter()
            .collect(),
        _ => strips,
    }
}

/// Intersects strip pairs in input order.
fn intersect_segments(a: &[FloatSegmentIn], b: &[FloatSegmentIn]) -> Vec<FloatSegmentIn> {
    let mut result = Vec::new();
    for left in a {
        for right in b {
            let start = left.left_offset.max(right.left_offset);
            let end = (left.left_offset + left.available_width)
                .min(right.left_offset + right.available_width);
            if end > start {
                result.push(FloatSegmentIn {
                    left_offset: start,
                    available_width: end - start,
                });
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(segments: Option<Vec<(f32, f32)>>, left: f32, right: f32) -> FloatZoneIn {
        FloatZoneIn {
            left_margin: left,
            right_margin: right,
            top_y: 0.0,
            bottom_y: 100.0,
            segments: segments.map(|strips| {
                strips
                    .into_iter()
                    .map(|(left_offset, available_width)| FloatSegmentIn {
                        left_offset,
                        available_width,
                    })
                    .collect()
            }),
            full_width_block: false,
            polygon: None,
            polygon_dist_left: 0.0,
            polygon_dist_right: 0.0,
            wrap_text: None,
        }
    }

    #[test]
    fn a_side_margin_clips_the_strips_of_a_zone_it_overlaps() {
        let zones = [
            zone(None, 40.0, 0.0),
            zone(Some(vec![(0.0, 300.0), (330.0, 270.0)]), 0.0, 0.0),
        ];
        let margins = floating_margins(0.0, 12.0, &zones, 0.0, 600.0);
        assert_eq!(
            margins
                .segments
                .as_deref()
                .expect("strips")
                .iter()
                .map(|s| (s.left_offset, s.available_width))
                .collect::<Vec<_>>(),
            vec![(40.0, 260.0), (330.0, 270.0)]
        );
        assert_eq!(available_width(&margins, 600.0), 530.0);
        assert_eq!((margins.left, margins.text_left()), (40.0, 40.0));
    }

    fn strips_of(strips: &[FloatSegmentIn]) -> Vec<(f32, f32)> {
        strips
            .iter()
            .map(|s| (s.left_offset, s.available_width))
            .collect()
    }

    #[test]
    fn a_tight_triangle_leaves_line_widths_its_rectangle_would_not() {
        // Right triangle over x 100..300, y 0..100: the hypotenuse reaches
        // x=120 at y=10 but x=300 at y=100. A bounding-rectangle zone would
        // exclude 100..300 on every line.
        let triangle = [(100.0, 0.0), (300.0, 100.0), (100.0, 100.0)];
        let top = polygon_line_segments(&triangle, 0.0, 0.0, None, 0.0, 10.0, 600.0);
        assert_eq!(strips_of(&top), vec![(0.0, 100.0), (120.0, 480.0)]);
        let bottom = polygon_line_segments(&triangle, 0.0, 0.0, None, 90.0, 100.0, 600.0);
        assert_eq!(strips_of(&bottom), vec![(0.0, 100.0), (300.0, 300.0)]);
        let total =
            |strips: &[FloatSegmentIn]| strips.iter().map(|s| s.available_width).sum::<f32>();
        assert!(total(&top) > total(&bottom) + 100.0);
    }

    #[test]
    fn polygon_wrap_text_selects_sides_and_distances_expand_the_slice() {
        let triangle = [(100.0, 0.0), (300.0, 100.0), (100.0, 100.0)];
        let left = polygon_line_segments(&triangle, 0.0, 0.0, Some("left"), 90.0, 100.0, 600.0);
        assert_eq!(strips_of(&left), vec![(0.0, 100.0)]);
        let right = polygon_line_segments(&triangle, 0.0, 0.0, Some("right"), 90.0, 100.0, 600.0);
        assert_eq!(strips_of(&right), vec![(300.0, 300.0)]);
        let largest =
            polygon_line_segments(&triangle, 0.0, 0.0, Some("largest"), 90.0, 100.0, 600.0);
        assert_eq!(strips_of(&largest), vec![(300.0, 300.0)]);
        // Wrap distances widen the excluded slice on both sides.
        let distanced = polygon_line_segments(&triangle, 12.0, 12.0, None, 90.0, 100.0, 600.0);
        assert_eq!(strips_of(&distanced), vec![(0.0, 88.0), (312.0, 288.0)]);
        // A line in the distance band below the polygon slices at its
        // bottom edge instead of clearing.
        let below = polygon_line_segments(&triangle, 0.0, 0.0, None, 100.0, 110.0, 600.0);
        assert_eq!(strips_of(&below), vec![(0.0, 100.0), (300.0, 300.0)]);
    }

    #[test]
    fn a_through_notch_keeps_the_strip_inside_the_concavity() {
        // C-shaped contour: outer x 100..300, notch x 200..300 open at
        // y 40..60. A line through the notch keeps the strip inside it.
        let c_shape = [
            (100.0, 0.0),
            (300.0, 0.0),
            (300.0, 40.0),
            (200.0, 40.0),
            (200.0, 60.0),
            (300.0, 60.0),
            (300.0, 100.0),
            (100.0, 100.0),
        ];
        let notch = polygon_line_segments(&c_shape, 0.0, 0.0, None, 45.0, 55.0, 600.0);
        assert_eq!(strips_of(&notch), vec![(0.0, 100.0), (200.0, 400.0)]);
        let solid = polygon_line_segments(&c_shape, 0.0, 0.0, None, 10.0, 20.0, 600.0);
        assert_eq!(strips_of(&solid), vec![(0.0, 100.0), (300.0, 300.0)]);
    }

    #[test]
    fn margins_alone_still_subtract_from_the_base_width() {
        let zones = [zone(None, 40.0, 10.0)];
        let margins = floating_margins(0.0, 12.0, &zones, 0.0, 600.0);
        assert!(margins.segments.is_none());
        assert_eq!(available_width(&margins, 600.0), 550.0);
    }
}
