//! Shapes a sheet's drawings anchor: placed and clipped like pictures, and
//! stacked with the pictures and charts of their drawing in anchor order.

use std::collections::HashMap;
use std::sync::Arc;

use ooxml_drawingml::{GeometryPathCommand, preset_geometry_to_path};
use xlsx_model::{ShapePathCommand, SheetChart, SheetPicture, SheetShape};

use crate::Viewport;
use crate::chart::{plot_rect_to_rect, resolve_chart_anchor, viewport_geometry};
use crate::display_list::{Align, DrawCmd, PathGradient, PathGradientStop, PathStroke, Rect};
use crate::geometry::GridGeometry;
use crate::picture::picture_command;

/// The pictures and shapes one frame shows, interleaved per anchor: a
/// drawing stacks its anchors in anchor order whatever kind each holds.
pub(crate) struct DrawingLayer {
    pending: Vec<Option<(String, usize, Vec<DrawCmd>)>>,
}

impl DrawingLayer {
    pub(crate) fn new(
        pictures: &[SheetPicture],
        shapes: &[SheetShape],
        geometry: &GridGeometry,
        viewport: &Viewport,
        frozen_rows: u32,
        frozen_cols: u32,
    ) -> Self {
        let mut drawings: Vec<&str> = Vec::new();
        for drawing in pictures
            .iter()
            .map(|picture| picture.drawing.as_str())
            .chain(shapes.iter().map(|shape| shape.drawing.as_str()))
        {
            if !drawings.contains(&drawing) {
                drawings.push(drawing);
            }
        }
        let rank = |drawing: &str| {
            drawings
                .iter()
                .position(|known| *known == drawing)
                .unwrap_or(0)
        };
        let mut pending: Vec<Option<(String, usize, Vec<DrawCmd>)>> = pictures
            .iter()
            .filter_map(|picture| {
                picture_command(picture, geometry, viewport, frozen_rows, frozen_cols).map(
                    |command| Some((picture.drawing.clone(), picture.anchor_index, vec![command])),
                )
            })
            .chain(shapes.iter().filter_map(|shape| {
                shape_commands(shape, geometry, viewport, frozen_rows, frozen_cols)
                    .map(|commands| Some((shape.drawing.clone(), shape.anchor_index, commands)))
            }))
            .collect();
        pending.sort_by_key(|slot| {
            slot.as_ref()
                .map(|(drawing, anchor_index, _)| (rank(drawing), *anchor_index))
        });
        Self { pending }
    }

    /// Paints the anchors `chart`'s drawing stacks beneath it.
    pub(crate) fn paint_below(&mut self, chart: &SheetChart, commands: &mut Vec<DrawCmd>) {
        for slot in &mut self.pending {
            if slot.as_ref().is_some_and(|(drawing, anchor_index, _)| {
                *drawing == chart.drawing && *anchor_index < chart.anchor_index
            }) && let Some((_, _, anchored)) = slot.take()
            {
                commands.extend(anchored);
            }
        }
    }

    /// Paints every anchor no chart covered, in stacking order.
    pub(crate) fn paint_rest(self, commands: &mut Vec<DrawCmd>) {
        commands.extend(
            self.pending
                .into_iter()
                .flatten()
                .flat_map(|(_, _, anchored)| anchored),
        );
    }
}

fn shape_commands(
    shape: &SheetShape,
    geometry: &GridGeometry,
    viewport: &Viewport,
    frozen_rows: u32,
    frozen_cols: u32,
) -> Option<Vec<DrawCmd>> {
    let resolved = resolve_chart_anchor(shape.anchor, geometry, frozen_rows, frozen_cols).ok()?;
    let (frame, clip) = viewport_geometry(resolved, geometry, viewport, frozen_rows, frozen_cols)?;
    let rect = plot_rect_to_rect(frame)?;
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return None;
    }
    let adjustments: HashMap<String, f64> = shape.adjustments.iter().cloned().collect();
    let aspect = f64::from(rect.w) / f64::from(rect.h);
    let normalized: Vec<GeometryPathCommand> = match &shape.custom_path {
        Some(path) => path.iter().map(custom_command).collect(),
        None => preset_geometry_to_path(&shape.preset, &adjustments, aspect)
            .unwrap_or_else(|| preset_geometry_to_path("rect", &adjustments, aspect).unwrap()),
    };
    let point = |x: f64, y: f64| {
        let x = if shape.flip_h { 1.0 - x } else { x };
        let y = if shape.flip_v { 1.0 - y } else { y };
        let px = f64::from(rect.x) + x * f64::from(rect.w);
        let py = f64::from(rect.y) + y * f64::from(rect.h);
        rotate(shape, rect, px, py)
    };
    let commands: Vec<GeometryPathCommand> = normalized
        .iter()
        .map(|command| map_command(command, &point))
        .collect();
    let mut out = Vec::new();
    out.push(DrawCmd::Path {
        commands: commands.clone(),
        fill: shape.fill.as_deref().unwrap_or("#00000000").into(),
        gradient: shape.gradient.as_ref().map(|gradient| {
            let (x1, y1, x2, y2) = gradient_vector(shape, rect, gradient.angle_deg);
            PathGradient {
                x1: x1 as f32,
                y1: y1 as f32,
                x2: x2 as f32,
                y2: y2 as f32,
                stops: gradient
                    .stops
                    .iter()
                    .map(|stop| PathGradientStop {
                        offset: stop.position as f32,
                        color: stop.color.as_str().into(),
                    })
                    .collect(),
            }
        }),
        stroke: shape.line.as_ref().map(|line| PathStroke {
            color: line.color.as_str().into(),
            width: line.width_pt as f32,
        }),
        clip: Some(clip),
    });
    if let Some(line) = &shape.line {
        for (arrow, at_start) in [(line.head_arrow, true), (line.tail_arrow, false)] {
            if arrow && let Some(head) = arrow_head(&commands, at_start, line.width_pt as f32) {
                out.push(DrawCmd::Path {
                    commands: head,
                    fill: line.color.as_str().into(),
                    gradient: None,
                    stroke: None,
                    clip: Some(clip),
                });
            }
        }
    }
    out.extend(text_commands(shape, rect, clip));
    Some(out)
}

fn custom_command(command: &ShapePathCommand) -> GeometryPathCommand {
    use GeometryPathCommand as C;
    match *command {
        ShapePathCommand::Move { x, y } => C::Move { x, y },
        ShapePathCommand::Line { x, y } => C::Line { x, y },
        ShapePathCommand::Quad { cpx, cpy, x, y } => C::Quad { cpx, cpy, x, y },
        ShapePathCommand::Cubic {
            cp1x,
            cp1y,
            cp2x,
            cp2y,
            x,
            y,
        } => C::Cubic {
            cp1x,
            cp1y,
            cp2x,
            cp2y,
            x,
            y,
        },
        ShapePathCommand::Close => C::Close,
    }
}

/// The gradient vector across the frame: stops span the frame's projection
/// on the angle, mirrored and rotated with the shape.
fn gradient_vector(shape: &SheetShape, rect: Rect, angle_deg: f64) -> (f64, f64, f64, f64) {
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    let half = (f64::from(rect.w) * cos.abs() + f64::from(rect.h) * sin.abs()) / 2.0;
    let (cx, cy) = (
        f64::from(rect.x + rect.w / 2.0),
        f64::from(rect.y + rect.h / 2.0),
    );
    let (dx, dy) = (
        cos * half * if shape.flip_h { -1.0 } else { 1.0 },
        sin * half * if shape.flip_v { -1.0 } else { 1.0 },
    );
    let (x1, y1) = rotate(shape, rect, cx - dx, cy - dy);
    let (x2, y2) = rotate(shape, rect, cx + dx, cy + dy);
    (x1, y1, x2, y2)
}

fn rotate(shape: &SheetShape, rect: Rect, x: f64, y: f64) -> (f64, f64) {
    if shape.rotation_deg == 0.0 {
        return (x, y);
    }
    let (cx, cy) = (
        f64::from(rect.x + rect.w / 2.0),
        f64::from(rect.y + rect.h / 2.0),
    );
    let (sin, cos) = shape.rotation_deg.to_radians().sin_cos();
    (
        cx + (x - cx) * cos - (y - cy) * sin,
        cy + (x - cx) * sin + (y - cy) * cos,
    )
}

fn map_command(
    command: &GeometryPathCommand,
    point: &impl Fn(f64, f64) -> (f64, f64),
) -> GeometryPathCommand {
    use GeometryPathCommand as C;
    match *command {
        C::Move { x, y } => {
            let (x, y) = point(x, y);
            C::Move { x, y }
        }
        C::Line { x, y } => {
            let (x, y) = point(x, y);
            C::Line { x, y }
        }
        C::Quad { cpx, cpy, x, y } => {
            let (cpx, cpy) = point(cpx, cpy);
            let (x, y) = point(x, y);
            C::Quad { cpx, cpy, x, y }
        }
        C::Cubic {
            cp1x,
            cp1y,
            cp2x,
            cp2y,
            x,
            y,
        } => {
            let (cp1x, cp1y) = point(cp1x, cp1y);
            let (cp2x, cp2y) = point(cp2x, cp2y);
            let (x, y) = point(x, y);
            C::Cubic {
                cp1x,
                cp1y,
                cp2x,
                cp2y,
                x,
                y,
            }
        }
        C::Close => C::Close,
    }
}

fn arrow_head(
    commands: &[GeometryPathCommand],
    at_start: bool,
    line_width: f32,
) -> Option<Vec<GeometryPathCommand>> {
    use GeometryPathCommand as C;
    let points: Vec<(f64, f64)> = commands
        .iter()
        .filter_map(|command| match *command {
            C::Move { x, y } | C::Line { x, y } => Some((x, y)),
            _ => None,
        })
        .collect();
    let (tip, from) = if at_start {
        (*points.first()?, *points.get(1)?)
    } else {
        (*points.last()?, *points.get(points.len().checked_sub(2)?)?)
    };
    let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
    let len = (dx * dx + dy * dy).sqrt();
    if len <= 0.0 {
        return None;
    }
    let (ux, uy) = (dx / len, dy / len);
    let size = f64::from((line_width * 4.0).clamp(6.0, 18.0));
    let base = (tip.0 - ux * size, tip.1 - uy * size);
    let half = size * 0.42;
    Some(vec![
        C::Move { x: tip.0, y: tip.1 },
        C::Line {
            x: base.0 - uy * half,
            y: base.1 + ux * half,
        },
        C::Line {
            x: base.0 + uy * half,
            y: base.1 - ux * half,
        },
        C::Close,
    ])
}

struct Line {
    text: String,
    size_pt: f32,
    bold: bool,
    italic: bool,
    color: Arc<str>,
    font_family: Option<Arc<str>>,
    align: Align,
    width: f32,
}

fn text_commands(shape: &SheetShape, rect: Rect, clip: Rect) -> Vec<DrawCmd> {
    let inset_x = 7.2f32.min(rect.w / 4.0);
    let inset_y = 3.6f32.min(rect.h / 4.0);
    let avail = (rect.w - 2.0 * inset_x).max(1.0);
    let mut lines: Vec<Line> = Vec::new();
    for paragraph in &shape.paragraphs {
        let align = match paragraph.align.as_deref() {
            Some("ctr") => Align::Center,
            Some("r") => Align::Right,
            _ => Align::Left,
        };
        for run in &paragraph.runs {
            for piece in run.text.split('\n') {
                if piece.is_empty() {
                    continue;
                }
                let size = run.size_pt as f32;
                for wrapped in wrap(piece, size, avail) {
                    lines.push(Line {
                        width: text_width(&wrapped, size),
                        text: wrapped,
                        size_pt: size,
                        bold: run.bold,
                        italic: run.italic,
                        color: run.color.as_deref().unwrap_or("#000000").into(),
                        font_family: run.font_family.as_deref().map(Arc::from),
                        align,
                    });
                }
            }
        }
    }
    if lines.is_empty() {
        return Vec::new();
    }
    let total: f32 = lines.iter().map(|line| line.size_pt * 1.2).sum();
    let mut y = match shape.text_anchor.as_deref() {
        Some("ctr") => rect.y + (rect.h - total) / 2.0,
        Some("b") => rect.y + rect.h - inset_y - total,
        _ => rect.y + inset_y,
    };
    lines
        .into_iter()
        .map(|line| {
            let baseline = y + line.size_pt * 0.95;
            y += line.size_pt * 1.2;
            let x = match line.align {
                Align::Left => rect.x + inset_x,
                Align::Center => rect.x + (rect.w - line.width) / 2.0,
                Align::Right => rect.x + rect.w - inset_x - line.width,
            };
            DrawCmd::Text {
                x,
                y: baseline,
                text: line.text.into(),
                font_size: line.size_pt,
                color: line.color,
                clip,
                align: Align::Left,
                bold: line.bold,
                italic: line.italic,
                underline: false,
                underline_style: None,
                strike: false,
                highlight: None,
                dashed_underline: false,
                font_family: line.font_family,
                number_format: None,
                ghost: false,
                chart: false,
                rotation_deg: None,
                rotation_box: None,
                rotation_valign: None,
                stacked: false,
                wrap: None,
                runs: Vec::new(),
            }
        })
        .collect()
}

fn text_width(text: &str, size_pt: f32) -> f32 {
    text.chars()
        .map(|c| {
            if c.is_ascii() {
                size_pt * 0.52
            } else {
                size_pt
            }
        })
        .sum()
}

fn wrap(text: &str, size_pt: f32, avail: f32) -> Vec<String> {
    if text_width(text, size_pt) <= avail {
        return vec![text.to_owned()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_inclusive(' ') {
        if !current.is_empty() && text_width(&current, size_pt) + text_width(word, size_pt) > avail
        {
            lines.push(current.trim_end().to_owned());
            current = String::new();
        }
        if text_width(word, size_pt) > avail {
            for c in word.chars() {
                if !current.is_empty()
                    && text_width(&current, size_pt) + text_width(&c.to_string(), size_pt) > avail
                {
                    lines.push(current.trim_end().to_owned());
                    current = String::new();
                }
                current.push(c);
            }
        } else {
            current.push_str(word);
        }
    }
    if !current.trim().is_empty() {
        lines.push(current.trim_end().to_owned());
    }
    if lines.is_empty() {
        lines.push(text.to_owned());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_model::{
        AnchorCell, AnchorExtent, ChartAnchor, PictureCrop, ShapeGradient, ShapeGradientStop,
        Sheet, Workbook,
    };

    fn anchor() -> ChartAnchor {
        ChartAnchor::OneCell {
            from: AnchorCell {
                col: 0,
                col_off: 0,
                row: 0,
                row_off: 0,
            },
            extent: AnchorExtent {
                cx: 952_500,
                cy: 476_250,
            },
        }
    }

    fn picture(media: &str, anchor_index: usize) -> SheetPicture {
        SheetPicture {
            media: media.into(),
            drawing: "xl/drawings/drawing1.xml".into(),
            anchor_index,
            anchor: anchor(),
            crop: PictureCrop::default(),
        }
    }

    fn shape(anchor_index: usize) -> SheetShape {
        SheetShape {
            drawing: "xl/drawings/drawing1.xml".into(),
            anchor_index,
            anchor: anchor(),
            preset: "rect".into(),
            adjustments: Vec::new(),
            flip_h: false,
            flip_v: false,
            rotation_deg: 0.0,
            fill: Some("#808080".into()),
            gradient: Some(ShapeGradient {
                angle_deg: 0.0,
                stops: vec![
                    ShapeGradientStop {
                        position: 0.0,
                        color: "#ff000080".into(),
                    },
                    ShapeGradientStop {
                        position: 1.0,
                        color: "#0000ff".into(),
                    },
                ],
            }),
            custom_path: None,
            line: None,
            paragraphs: Vec::new(),
            text_anchor: None,
            connector: false,
        }
    }

    #[test]
    fn pictures_and_shapes_stack_in_anchor_order() {
        let wb = Workbook::default();
        let sheet = Sheet::new("Sheet1");
        let geometry = GridGeometry::new(&sheet, &wb.styles);
        let viewport = Viewport {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 600.0,
        };
        let layer = DrawingLayer::new(
            &[
                picture("xl/media/below.png", 0),
                picture("xl/media/above.png", 2),
            ],
            &[shape(1)],
            &geometry,
            &viewport,
            0,
            0,
        );
        let mut commands = Vec::new();
        layer.paint_rest(&mut commands);
        let kinds: Vec<&str> = commands
            .iter()
            .map(|command| match command {
                DrawCmd::Image { asset_id, .. } if asset_id.ends_with("below.png") => "below",
                DrawCmd::Image { .. } => "above",
                DrawCmd::Path { gradient, .. } => {
                    let gradient = gradient.as_ref().unwrap();
                    assert_eq!(gradient.stops.len(), 2);
                    assert!(gradient.x2 > gradient.x1);
                    assert_eq!(gradient.y1, gradient.y2);
                    "shape"
                }
                _ => "other",
            })
            .collect();
        assert_eq!(kinds, ["below", "shape", "above"]);
    }
}
