//! Word "print markup" comment balloons: the page shrinks to make room for
//! a grey margin area and each anchored comment prints as a balloon there.
//! Layout and pagination are untouched; this runs on the painted ops.

use std::collections::HashMap;

use ooxml_pdf::{Affine, Op, Paint, Path, PathSeg, Point, Rect, Stroke, TextMode};

use super::Result;
use super::adapter::Painter;
use super::geometry::{BoxPx, PT, fill, number, paint};
use crate::display_list::{DisplayPage, TextRunPrimitive};

/// One comment to print as a balloon.
#[derive(Debug, Clone)]
pub struct PrintMarkupComment {
    pub id: i64,
    pub initials: Option<String>,
    pub text: String,
    pub parent_id: Option<i64>,
    pub resolved: bool,
    /// Author color as `#rrggbb`.
    pub color: String,
}

/// One comment-range wash rectangle (page-local px) anchoring a balloon.
#[derive(Debug, Clone, Copy)]
pub struct PrintMarkupAnchor {
    pub comment_id: i64,
    pub page: u32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Print-markup state for one PDF export.
#[derive(Debug, Clone)]
pub struct PrintMarkup {
    comments: Vec<PrintMarkupComment>,
    anchors: Vec<PrintMarkupAnchor>,
    labels: HashMap<i64, String>,
}

const TX: f32 = 1.0;
const GREY_RIGHT_INSET: f32 = 9.6;
const GREY_GAP: f32 = 9.5;
const GREY_W: f32 = 257.0;
const BALLOON_X_OFF: f32 = 28.5;
const BALLOON_W: f32 = 232.7;
const TEXT_INSET: f32 = 8.0;
const FONT_PT: f32 = 10.0;
const LINE_H: f32 = 11.9;
const BOX_PAD: f32 = 1.6;
const BASELINE_OFF: f32 = 10.0;
const STACK_GAP: f32 = 3.0;

impl PrintMarkup {
    pub fn new(comments: Vec<PrintMarkupComment>, anchors: Vec<PrintMarkupAnchor>) -> Self {
        let labels = balloon_labels(&comments, &anchors);
        Self {
            comments,
            anchors,
            labels,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.labels.is_empty()
    }
}

/// `AS1` / `1` for roots (numbered per initials), `AS1R2` for replies.
fn balloon_labels(
    comments: &[PrintMarkupComment],
    anchors: &[PrintMarkupAnchor],
) -> HashMap<i64, String> {
    let by_id: HashMap<i64, &PrintMarkupComment> = comments
        .iter()
        .map(|comment| (comment.id, comment))
        .collect();
    let mut order: Vec<i64> = Vec::new();
    for anchor in anchors {
        if by_id.contains_key(&anchor.comment_id) && !order.contains(&anchor.comment_id) {
            order.push(anchor.comment_id);
        }
    }
    let anchored: std::collections::HashSet<i64> = order.iter().copied().collect();
    let root_of = |comment: &PrintMarkupComment| -> Option<i64> {
        let mut current = comment;
        let mut seen = std::collections::HashSet::new();
        while let Some(parent) = current.parent_id {
            if !seen.insert(current.id) {
                return None;
            }
            current = by_id.get(&parent)?;
        }
        (current.id != comment.id).then_some(current.id)
    };
    let mut labels = HashMap::new();
    let mut counters: HashMap<String, u32> = HashMap::new();
    for &id in &order {
        let comment = by_id[&id];
        if root_of(comment).is_some_and(|root| anchored.contains(&root)) {
            continue;
        }
        let initials = comment
            .initials
            .as_deref()
            .map(str::trim)
            .filter(|initials| !initials.is_empty())
            .unwrap_or_default()
            .to_owned();
        let counter = counters.entry(initials.clone()).or_insert(0);
        *counter += 1;
        labels.insert(id, format!("{initials}{counter}"));
    }
    let mut reply_counters: HashMap<i64, u32> = HashMap::new();
    for &id in &order {
        if labels.contains_key(&id) {
            continue;
        }
        let Some(root) = root_of(by_id[&id]) else {
            continue;
        };
        let Some(root_label) = labels.get(&root).cloned() else {
            continue;
        };
        let counter = reply_counters.entry(root).or_insert(1);
        *counter += 1;
        labels.insert(id, format!("{root_label}R{counter}"));
    }
    labels
}

struct Balloon<'a> {
    comment: &'a PrintMarkupComment,
    lines: Vec<Vec<(String, bool)>>,
    anchor_end: (f32, f32),
    top: f32,
    height: f32,
}

pub(super) fn paint_print_markup(
    painter: &mut Painter<'_, '_>,
    page: &DisplayPage,
    index: u32,
    markup: &PrintMarkup,
) -> Result<()> {
    let page_w = number(&page.width)? * PT;
    let page_h = number(&page.height)? * PT;
    let right_margin = page
        .content_bounds
        .as_ref()
        .map(|bounds| {
            Ok::<f32, super::PdfAdapterError>(
                page_w - (number(&bounds.x)? + number(&bounds.width)?) * PT,
            )
        })
        .transpose()?
        .unwrap_or(72.0)
        .clamp(0.0, page_w * 0.6);
    let content_right = page_w - right_margin;
    let scale =
        ((page_w - GREY_RIGHT_INSET - TX) / (content_right + GREY_GAP + GREY_W)).clamp(0.4, 0.98);
    let ty = page_h * (1.0 - scale) / 2.0;
    let map = |x: f32, y: f32| (scale * x + TX, scale * y + ty);

    for (position, op) in painter.ops.iter_mut().enumerate() {
        if position > 0 {
            transform_op(op, scale, TX, ty);
        }
    }
    let (grey_x, grey_y) = map(content_right + GREY_GAP, 0.0);
    let grey = fill(
        rect_path(grey_x, grey_y, GREY_W * scale, page_h * scale),
        paint("#f2f2f2", 1.0)?,
    );
    painter.ops.insert(1.min(painter.ops.len()), grey);
    for artifact in &mut painter.artifacts {
        artifact.ops = (artifact.ops.start + 1)..(artifact.ops.end + 1);
    }

    let mut balloons = page_balloons(markup, index, page_h);
    stack_balloons(&mut balloons, page_h);
    let balloon_x = content_right + BALLOON_X_OFF;
    let mut reading_index = painter
        .ops
        .iter()
        .filter(|op| matches!(op, Op::GlyphRun(_)))
        .count();
    let label_family = pick_family(
        painter,
        &[
            "Times New Roman",
            "Liberation Serif",
            "Times",
            "Georgia",
            "Cambria",
        ],
        true,
    );
    let body_family = pick_family(
        painter,
        &[
            "Calibri",
            "Aptos",
            "Arial",
            "Helvetica",
            "Liberation Sans",
            "Carlito",
            "Verdana",
            "Times New Roman",
        ],
        false,
    );
    let first_balloon_op = painter.ops.len();
    for balloon in &balloons {
        let (box_x, box_y) = map(balloon_x, balloon.top);
        let box_w = BALLOON_W * scale;
        let box_h = balloon.height * scale;
        let color = parse_color(&balloon.comment.color);
        let (border, fill_color, label_color, body_color) = if balloon.comment.resolved {
            (
                mix(color, 0.72),
                mix(color, 0.96),
                mix(color, 0.72),
                "#8a8a8a".to_owned(),
            )
        } else {
            (
                balloon.comment.color.clone(),
                mix(color, 0.85),
                balloon.comment.color.clone(),
                "#000000".to_owned(),
            )
        };
        let (end_x, end_y) = map(balloon.anchor_end.0, balloon.anchor_end.1);
        let connector = Path(vec![
            PathSeg::MoveTo(Point { x: end_x, y: end_y }),
            PathSeg::LineTo(Point {
                x: box_x,
                y: box_y + BASELINE_OFF * scale - 3.0 * scale,
            }),
        ]);
        painter.ops.push(Op::StrokePath {
            path: connector,
            stroke: Stroke {
                width: 0.75 * scale,
                cap: ooxml_pdf::LineCap::Butt,
                join: ooxml_pdf::LineJoin::Miter,
                miter_limit: 4.0,
                dash: None,
            },
            paint: paint(&border, 1.0)?,
        });
        let outline = rounded_rect_path(box_x, box_y, box_w, box_h, 4.0 * scale);
        painter
            .ops
            .push(fill(outline.clone(), paint(&fill_color, 1.0)?));
        painter.ops.push(Op::StrokePath {
            path: outline,
            stroke: Stroke {
                width: 0.75 * scale,
                cap: ooxml_pdf::LineCap::Butt,
                join: ooxml_pdf::LineJoin::Miter,
                miter_limit: 4.0,
                dash: None,
            },
            paint: paint(&border, 1.0)?,
        });
        for (line_index, line) in balloon.lines.iter().enumerate() {
            let baseline_v = balloon.top + BASELINE_OFF + line_index as f32 * LINE_H;
            let (_, baseline) = map(0.0, baseline_v);
            let mut cursor_v = balloon_x + TEXT_INSET;
            for (text, bold) in line {
                if text.trim().is_empty() {
                    cursor_v += text_width(text, *bold);
                    continue;
                }
                let (x, _) = map(cursor_v, 0.0);
                let (family, family_bold) = if *bold { &label_family } else { &body_family };
                let run = text_run(
                    text,
                    x / PT,
                    baseline / PT,
                    text_width(text, *bold) * scale / PT,
                    family,
                    *family_bold,
                    FONT_PT * scale / PT,
                    if *bold { &label_color } else { &body_color },
                );
                let bounds = BoxPx::new(0.0, 0.0, page_w / PT, page_h / PT)?;
                painter.ops.push(Op::PushState);
                let painted = painter.text_run(&run, bounds, 1.0, reading_index);
                painter.ops.push(Op::PopState);
                painted?;
                reading_index += 1;
                cursor_v += text_width(text, *bold);
            }
        }
    }
    for op in &mut painter.ops[first_balloon_op..] {
        if let Op::GlyphRun(run) = op {
            run.reading_index = reading_index as u32;
            reading_index += 1;
        }
    }
    Ok(())
}

fn page_balloons<'a>(markup: &'a PrintMarkup, page: u32, _page_h: f32) -> Vec<Balloon<'a>> {
    let by_id: HashMap<i64, &PrintMarkupComment> = markup
        .comments
        .iter()
        .map(|comment| (comment.id, comment))
        .collect();
    let mut order: Vec<i64> = Vec::new();
    let mut rects: HashMap<i64, Vec<&PrintMarkupAnchor>> = HashMap::new();
    for anchor in markup.anchors.iter().filter(|anchor| anchor.page == page) {
        if !rects.contains_key(&anchor.comment_id) {
            order.push(anchor.comment_id);
        }
        rects.entry(anchor.comment_id).or_default().push(anchor);
    }
    let mut balloons = Vec::new();
    for id in order {
        let (Some(comment), Some(label)) = (by_id.get(&id), markup.labels.get(&id)) else {
            continue;
        };
        let rects = &rects[&id];
        let first = rects[0];
        let last = rects[rects.len() - 1];
        let lines = wrap_balloon_text(label, &comment.text);
        let height = lines.len() as f32 * LINE_H + BOX_PAD;
        let anchor_top = first.y * PT;
        let anchor_h = first.h * PT;
        balloons.push(Balloon {
            comment,
            lines,
            anchor_end: ((last.x + last.w) * PT, (last.y + last.h / 2.0) * PT),
            top: anchor_top + (anchor_h - height) / 2.0,
            height,
        });
    }
    balloons
}

fn stack_balloons(balloons: &mut [Balloon<'_>], page_h: f32) {
    balloons.sort_by(|a, b| a.top.total_cmp(&b.top));
    let mut next_top = 2.0;
    for balloon in balloons.iter_mut() {
        balloon.top = balloon.top.max(next_top);
        next_top = balloon.top + balloon.height + STACK_GAP;
    }
    let overflow = next_top - STACK_GAP - (page_h - 2.0);
    if overflow > 0.0 {
        let mut limit = page_h - 2.0;
        for balloon in balloons.iter_mut().rev() {
            balloon.top = (balloon.top - overflow)
                .min(limit - balloon.height)
                .max(2.0);
            limit = balloon.top - STACK_GAP;
        }
    }
}

/// Wraps `Commented [label]: text` into lines of (segment, is_label) runs.
fn wrap_balloon_text(label: &str, text: &str) -> Vec<Vec<(String, bool)>> {
    let label_text = format!("Commented [{label}]:");
    let body = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let max_width = BALLOON_W - 2.0 * TEXT_INSET;
    let mut lines: Vec<Vec<(String, bool)>> = Vec::new();
    let mut line: Vec<(String, bool)> = vec![(label_text, true)];
    let mut line_width = text_width(&line[0].0, true);
    for word in body.split(' ').filter(|word| !word.is_empty()) {
        let word_width = text_width(word, false);
        let space_width = text_width(" ", false);
        if line_width + space_width + word_width <= max_width
            || line.len() == 1
                && lines.is_empty()
                && line_width <= max_width
                && word_width > max_width
        {
            if let Some((last, false)) = line.last_mut() {
                last.push(' ');
                last.push_str(word);
            } else {
                line.push((format!(" {word}"), false));
            }
            line_width += space_width + word_width;
        } else {
            lines.push(std::mem::take(&mut line));
            line = vec![(word.to_owned(), false)];
            line_width = word_width;
        }
    }
    lines.push(line);
    lines
}

fn text_width(text: &str, bold: bool) -> f32 {
    let factor = if bold { 1.04 } else { 1.0 };
    text.chars()
        .map(|ch| {
            let em = match ch {
                ' ' => 0.28,
                'i' | 'l' | 'j' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' | '(' | ')' | '['
                | ']' => 0.32,
                'm' | 'w' | 'M' | 'W' => 0.86,
                'A'..='Z' => 0.68,
                '0'..='9' => 0.56,
                ch if (ch as u32) >= 0x2e80 => 1.0,
                _ => 0.5,
            };
            em * FONT_PT * factor
        })
        .sum()
}

fn pick_family(painter: &Painter<'_, '_>, candidates: &[&str], bold: bool) -> (String, bool) {
    for want_bold in [bold, !bold] {
        for candidate in candidates {
            let key = format!("{}|{}|0", candidate.to_lowercase(), u8::from(want_bold));
            if painter.chains.contains_key(&key) {
                return ((*candidate).to_owned(), want_bold);
            }
        }
    }
    let mut keys: Vec<&String> = painter
        .chains
        .keys()
        .filter(|key| {
            let family = key.split('|').next().unwrap_or_default();
            key.rsplit('|').next() == Some("0")
                && !family.contains("symbol")
                && !family.contains("wingdings")
                && !family.contains("math")
                && !family.contains(',')
        })
        .collect();
    keys.sort_by_key(|key| {
        let bold_key = key.split('|').nth(1) == Some("1");
        (bold_key != bold, (*key).clone())
    });
    keys.first()
        .map(|key| {
            (
                key.split('|').next().unwrap_or("Calibri").to_owned(),
                key.split('|').nth(1) == Some("1"),
            )
        })
        .unwrap_or_else(|| ("Calibri".to_owned(), bold))
}

fn text_run(
    text: &str,
    x: f32,
    baseline_y: f32,
    width: f32,
    family: &str,
    bold: bool,
    size_px: f32,
    color: &str,
) -> TextRunPrimitive {
    serde_json::from_value(serde_json::json!({
        "text": text,
        "x": x,
        "baselineY": baseline_y,
        "width": width,
        "font": format!("{} {}px {}, sans-serif", if bold { 700 } else { 400 }, size_px, family),
        "color": color,
    }))
    .expect("balloon text run")
}

fn rect_path(x: f32, y: f32, w: f32, h: f32) -> Path {
    Path(vec![
        PathSeg::MoveTo(Point { x, y }),
        PathSeg::LineTo(Point { x: x + w, y }),
        PathSeg::LineTo(Point { x: x + w, y: y + h }),
        PathSeg::LineTo(Point { x, y: y + h }),
        PathSeg::Close,
    ])
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = r * 0.552_284_8;
    let (right, bottom) = (x + w, y + h);
    Path(vec![
        PathSeg::MoveTo(Point { x: x + r, y }),
        PathSeg::LineTo(Point { x: right - r, y }),
        PathSeg::CubicTo(
            Point {
                x: right - r + k,
                y,
            },
            Point {
                x: right,
                y: y + r - k,
            },
            Point { x: right, y: y + r },
        ),
        PathSeg::LineTo(Point {
            x: right,
            y: bottom - r,
        }),
        PathSeg::CubicTo(
            Point {
                x: right,
                y: bottom - r + k,
            },
            Point {
                x: right - r + k,
                y: bottom,
            },
            Point {
                x: right - r,
                y: bottom,
            },
        ),
        PathSeg::LineTo(Point {
            x: x + r,
            y: bottom,
        }),
        PathSeg::CubicTo(
            Point {
                x: x + r - k,
                y: bottom,
            },
            Point {
                x,
                y: bottom - r + k,
            },
            Point { x, y: bottom - r },
        ),
        PathSeg::LineTo(Point { x, y: y + r }),
        PathSeg::CubicTo(
            Point { x, y: y + r - k },
            Point { x: x + r - k, y },
            Point { x: x + r, y },
        ),
        PathSeg::Close,
    ])
}

fn parse_color(value: &str) -> (u8, u8, u8) {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() == 6 {
        let byte = |index: usize| u8::from_str_radix(&hex[index..index + 2], 16).unwrap_or(0);
        (byte(0), byte(2), byte(4))
    } else {
        (0, 0, 0)
    }
}

/// Mixes a color toward white by `white` (0..=1), as `#rrggbb`.
fn mix(color: (u8, u8, u8), white: f32) -> String {
    let channel = |value: u8| (f32::from(value) + (255.0 - f32::from(value)) * white).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(color.0),
        channel(color.1),
        channel(color.2)
    )
}

fn transform_op(op: &mut Op, scale: f32, tx: f32, ty: f32) {
    let point = |point: &mut Point| {
        point.x = scale * point.x + tx;
        point.y = scale * point.y + ty;
    };
    let rect = |rect: &mut Rect| {
        rect.x = scale * rect.x + tx;
        rect.y = scale * rect.y + ty;
        rect.width *= scale;
        rect.height *= scale;
    };
    let path = |path: &mut Path| {
        for segment in &mut path.0 {
            match segment {
                PathSeg::MoveTo(p) | PathSeg::LineTo(p) => point(p),
                PathSeg::CubicTo(a, b, c) => {
                    point(a);
                    point(b);
                    point(c);
                }
                PathSeg::Close => {}
            }
        }
    };
    let stroke = |stroke: &mut Stroke| {
        stroke.width *= scale;
        if let Some(dash) = &mut stroke.dash {
            for value in &mut dash.array {
                *value *= scale;
            }
            dash.offset *= scale;
        }
    };
    let paint = |paint: &mut Paint| match paint {
        Paint::Solid(_) => {}
        Paint::Linear(gradient) => {
            point(&mut gradient.start);
            point(&mut gradient.end);
        }
        Paint::Radial(gradient) => {
            point(&mut gradient.start);
            point(&mut gradient.end);
            gradient.start_radius *= scale;
            gradient.end_radius *= scale;
        }
        _ => {}
    };
    match op {
        Op::PushState | Op::PopState => {}
        Op::Transform(Affine([a, b, c, d, e, f])) => {
            *a *= scale;
            *b *= scale;
            *c *= scale;
            *d *= scale;
            *e = scale * *e + tx;
            *f = scale * *f + ty;
        }
        Op::Clip { path: p, .. } => path(p),
        Op::FillPath {
            path: p,
            paint: paint_value,
            ..
        } => {
            path(p);
            paint(paint_value);
        }
        Op::StrokePath {
            path: p,
            stroke: stroke_value,
            paint: paint_value,
        } => {
            path(p);
            stroke(stroke_value);
            paint(paint_value);
        }
        Op::Image { rect: r, .. } => rect(r),
        Op::GlyphRun(run) => {
            run.size *= scale;
            point(&mut run.origin);
            for glyph in &mut run.glyphs {
                glyph.x *= scale;
                glyph.y *= scale;
                glyph.advance *= scale;
            }
            paint(&mut run.paint);
            match &mut run.mode {
                TextMode::Stroke(s) | TextMode::FillStroke(s) => stroke(s),
                _ => {}
            }
        }
        Op::Group { ops, .. } => {
            for op in ops {
                transform_op(op, scale, tx, ty);
            }
        }
        Op::Link { rects, .. } => {
            for r in rects {
                rect(r);
            }
        }
        Op::Dest { point: p, .. } => point(p),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use ooxml_pdf::Color;

    use super::*;

    fn comment(id: i64, initials: Option<&str>, parent_id: Option<i64>) -> PrintMarkupComment {
        PrintMarkupComment {
            id,
            initials: initials.map(str::to_owned),
            text: "note".into(),
            parent_id,
            resolved: false,
            color: "#d13438".into(),
        }
    }

    fn anchor(comment_id: i64) -> PrintMarkupAnchor {
        PrintMarkupAnchor {
            comment_id,
            page: 0,
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        }
    }

    #[test]
    fn labels_number_roots_per_initials_and_replies_by_thread() {
        let comments = vec![
            comment(1, Some("AS"), None),
            comment(2, Some("AS"), Some(1)),
            comment(3, Some("AS"), Some(1)),
            comment(4, Some("NB"), None),
            comment(5, None, None),
            comment(6, None, None),
            comment(7, Some("AS"), None),
        ];
        let anchors: Vec<_> = (1..=7).map(anchor).collect();
        let labels = balloon_labels(&comments, &anchors);
        assert_eq!(labels[&1], "AS1");
        assert_eq!(labels[&2], "AS1R2");
        assert_eq!(labels[&3], "AS1R3");
        assert_eq!(labels[&4], "NB1");
        assert_eq!(labels[&5], "1");
        assert_eq!(labels[&6], "2");
        assert_eq!(labels[&7], "AS2");
    }

    #[test]
    fn wrap_keeps_label_with_first_line_and_wraps_body() {
        let lines = wrap_balloon_text("AS1", &"word ".repeat(30));
        assert!(lines.len() > 1);
        assert_eq!(lines[0][0], ("Commented [AS1]:".to_owned(), true));
        let single = wrap_balloon_text("1", "");
        assert_eq!(single.len(), 1);
        assert_eq!(single[0][0].0, "Commented [1]:");
    }

    #[test]
    fn transform_scales_ops() {
        let mut op = Op::FillPath {
            path: rect_path(10.0, 20.0, 30.0, 40.0),
            rule: ooxml_pdf::FillRule::NonZero,
            paint: Paint::Solid(Color {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            }),
        };
        transform_op(&mut op, 0.5, 1.0, 100.0);
        let Op::FillPath { path, .. } = op else {
            panic!("fill")
        };
        assert_eq!(path.0[0], PathSeg::MoveTo(Point { x: 6.0, y: 110.0 }));
        assert_eq!(path.0[2], PathSeg::LineTo(Point { x: 21.0, y: 130.0 }));
    }
}
