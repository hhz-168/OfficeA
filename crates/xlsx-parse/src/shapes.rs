//! The autoshapes and connectors a sheet's drawings anchor, as a frame draws them.

use xlsx_model::{
    ShapeGradient, ShapeGradientStop, ShapeLine, ShapeParagraph, ShapePathCommand, ShapeTextRun,
    SheetShape, Theme,
};

use crate::MAX_CHART_ANCHORS;
use crate::chart::{NS_SPREADSHEET_DRAWING, anchor_geometry, is_anchor, sheet_drawings};
use crate::package::PreservedPackage;
use crate::tree::{Element, parse_tree};

const MAX_PARAGRAPHS: usize = 64;
const MAX_RUNS: usize = 256;

/// Every shape the drawings of the sheet stored at `sheet_path` anchor directly
/// and do not hide, in drawing then anchor order. Colors resolve against
/// `theme`; a drawing that does not read contributes nothing.
pub fn sheet_shapes(
    parts: &[(String, Vec<u8>)],
    sheet_path: &str,
    theme: &Theme,
) -> Vec<SheetShape> {
    let Ok(drawings) = sheet_drawings(parts, sheet_path) else {
        return Vec::new();
    };
    let mut shapes = Vec::new();
    for (drawing, bytes) in drawings {
        let Ok(root) = parse_tree(bytes) else {
            continue;
        };
        if !root.is(NS_SPREADSHEET_DRAWING, "wsDr") {
            continue;
        }
        for (anchor_index, element) in root
            .child_elements()
            .filter(is_anchor)
            .enumerate()
            .take(MAX_CHART_ANCHORS)
        {
            let Some((node, connector)) = element.child_elements().find_map(|child| {
                if child.is(NS_SPREADSHEET_DRAWING, "sp") {
                    Some((child, false))
                } else if child.is(NS_SPREADSHEET_DRAWING, "cxnSp") {
                    Some((child, true))
                } else {
                    None
                }
            }) else {
                continue;
            };
            if hidden(node) {
                continue;
            }
            let Ok(anchor) = anchor_geometry(element) else {
                continue;
            };
            shapes.push(parse_shape(
                drawing.clone(),
                anchor_index,
                anchor,
                node,
                connector,
                theme,
            ));
            if shapes.len() >= MAX_CHART_ANCHORS {
                return shapes;
            }
        }
    }
    shapes
}

fn hidden(node: &Element) -> bool {
    node.child_elements()
        .find(|child| matches!(child.local_name(), "nvSpPr" | "nvCxnSpPr"))
        .and_then(|properties| properties.child("cNvPr"))
        .and_then(|properties| properties.attribute_local("hidden"))
        .is_some_and(|hidden| matches!(hidden, "1" | "true"))
}

fn parse_shape(
    drawing: String,
    anchor_index: usize,
    anchor: xlsx_model::ChartAnchor,
    node: &Element,
    connector: bool,
    theme: &Theme,
) -> SheetShape {
    let sp_pr = node.child("spPr");
    let xfrm = sp_pr.and_then(|pr| pr.child("xfrm"));
    let flag = |name: &str| {
        xfrm.and_then(|x| x.attribute_local(name))
            .is_some_and(|value| matches!(value, "1" | "true"))
    };
    let geom = sp_pr.and_then(|pr| pr.child("prstGeom"));
    let preset = geom
        .and_then(|g| g.attribute_local("prst"))
        .unwrap_or(if connector {
            "straightConnector1"
        } else {
            "rect"
        })
        .to_owned();
    let adjustments = geom
        .and_then(|g| g.child("avLst"))
        .map(|list| {
            list.child_elements()
                .filter(|gd| gd.local_name() == "gd")
                .filter_map(|gd| {
                    let name = gd.attribute_local("name")?.to_owned();
                    let value = gd
                        .attribute_local("fmla")?
                        .strip_prefix("val ")?
                        .trim()
                        .parse::<f64>()
                        .ok()?
                        / 100_000.0;
                    Some((name, value))
                })
                .collect()
        })
        .unwrap_or_default();
    let style = node.child("style");
    let (fill, gradient) = match fill_of(sp_pr, theme) {
        Some((fill, gradient)) => (fill, gradient),
        None => (style_ref_color(style, "fillRef", theme), None),
    };
    let line = line_of(sp_pr, theme).or_else(|| {
        style_ref_color(style, "lnRef", theme).map(|color| ShapeLine {
            color,
            width_pt: 0.75,
            dash: None,
            head_arrow: false,
            tail_arrow: false,
        })
    });
    let tx_body = node.child("txBody");
    SheetShape {
        drawing,
        anchor_index,
        anchor,
        preset,
        adjustments,
        flip_h: flag("flipH"),
        flip_v: flag("flipV"),
        rotation_deg: xfrm
            .and_then(|x| x.attribute_local("rot"))
            .and_then(|rot| rot.parse::<f64>().ok())
            .map_or(0.0, |rot| rot / 60_000.0),
        fill,
        gradient,
        custom_path: sp_pr
            .and_then(|pr| pr.child("custGeom"))
            .and_then(custom_path),
        line,
        paragraphs: tx_body.map_or_else(Vec::new, |body| paragraphs(body, theme)),
        text_anchor: tx_body
            .and_then(|body| body.child("bodyPr"))
            .and_then(|pr| pr.attribute_local("anchor"))
            .map(str::to_owned),
        connector,
    }
}

/// `Some((None, None))` is an authored no-fill; `None` leaves the style
/// reference. A gradient keeps its stops' average as the solid fill.
fn fill_of(
    sp_pr: Option<&Element>,
    theme: &Theme,
) -> Option<(Option<String>, Option<ShapeGradient>)> {
    let pr = sp_pr?;
    if pr.child("noFill").is_some() {
        return Some((None, None));
    }
    if let Some(fill) = pr.child("solidFill") {
        return Some((color_of(fill, theme), None));
    }
    if let Some(gradient) = pr.child("gradFill") {
        let mut stops: Vec<ShapeGradientStop> = gradient
            .child("gsLst")
            .map(|list| {
                list.child_elements()
                    .filter(|gs| gs.local_name() == "gs")
                    .filter_map(|gs| {
                        Some(ShapeGradientStop {
                            position: gs
                                .attribute_local("pos")
                                .and_then(|pos| pos.parse::<f64>().ok())
                                .map_or(0.0, |pos| (pos / 100_000.0).clamp(0.0, 1.0)),
                            color: color_of(gs, theme)?,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        stops.sort_by(|a, b| a.position.total_cmp(&b.position));
        let colors: Vec<String> = stops.iter().map(|stop| stop.color.clone()).collect();
        let linear = gradient.child("lin").map(|lin| ShapeGradient {
            angle_deg: lin
                .attribute_local("ang")
                .and_then(|ang| ang.parse::<f64>().ok())
                .map_or(0.0, |ang| ang / 60_000.0),
            stops,
        });
        return Some((average(&colors), linear.filter(|g| g.stops.len() >= 2)));
    }
    None
}

/// A custom geometry path in frame fractions. Guide references resolve only
/// through `val` guides; an arc becomes cubic segments. A path that does not
/// resolve whole contributes nothing.
fn custom_path(geom: &Element) -> Option<Vec<ShapePathCommand>> {
    let mut guides = std::collections::HashMap::new();
    for list_name in ["avLst", "gdLst"] {
        if let Some(list) = geom.child(list_name) {
            for gd in list.child_elements().filter(|gd| gd.local_name() == "gd") {
                if let (Some(name), Some(value)) = (
                    gd.attribute_local("name"),
                    gd.attribute_local("fmla")
                        .and_then(|fmla| fmla.strip_prefix("val "))
                        .and_then(|value| value.trim().parse::<f64>().ok()),
                ) {
                    guides.insert(name.to_owned(), value);
                }
            }
        }
    }
    let coord = |value: &str| -> Option<f64> {
        value
            .parse::<f64>()
            .ok()
            .or_else(|| guides.get(value).copied())
    };
    let mut commands = Vec::new();
    let mut current = (0.0, 0.0);
    for path in geom
        .child("pathLst")?
        .child_elements()
        .filter(|path| path.local_name() == "path")
    {
        let width = path
            .attribute_local("w")
            .and_then(|w| w.parse::<f64>().ok())?;
        let height = path
            .attribute_local("h")
            .and_then(|h| h.parse::<f64>().ok())?;
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        let point = |pt: &Element| -> Option<(f64, f64)> {
            Some((
                coord(pt.attribute_local("x")?)? / width,
                coord(pt.attribute_local("y")?)? / height,
            ))
        };
        let points = |node: &Element| -> Option<Vec<(f64, f64)>> {
            node.child_elements()
                .filter(|pt| pt.local_name() == "pt")
                .map(point)
                .collect()
        };
        for node in path.child_elements() {
            if commands.len() > 16_384 {
                return None;
            }
            match node.local_name() {
                "moveTo" => {
                    let pts = points(node)?;
                    let (x, y) = *pts.first()?;
                    commands.push(ShapePathCommand::Move { x, y });
                    current = (x, y);
                }
                "lnTo" => {
                    let pts = points(node)?;
                    let (x, y) = *pts.first()?;
                    commands.push(ShapePathCommand::Line { x, y });
                    current = (x, y);
                }
                "quadBezTo" => {
                    let pts = points(node)?;
                    let (cpx, cpy) = *pts.first()?;
                    let (x, y) = *pts.get(1)?;
                    commands.push(ShapePathCommand::Quad { cpx, cpy, x, y });
                    current = (x, y);
                }
                "cubicBezTo" => {
                    let pts = points(node)?;
                    let (cp1x, cp1y) = *pts.first()?;
                    let (cp2x, cp2y) = *pts.get(1)?;
                    let (x, y) = *pts.get(2)?;
                    commands.push(ShapePathCommand::Cubic {
                        cp1x,
                        cp1y,
                        cp2x,
                        cp2y,
                        x,
                        y,
                    });
                    current = (x, y);
                }
                "arcTo" => {
                    let attr =
                        |name: &str| node.attribute_local(name).and_then(&coord);
                    let (w_r, h_r) = (attr("wR")? / width, attr("hR")? / height);
                    let start = attr("stAng")? / 60_000.0;
                    let sweep = attr("swAng")? / 60_000.0;
                    if w_r <= 0.0 || h_r <= 0.0 {
                        return None;
                    }
                    let center = (
                        current.0 - w_r * start.to_radians().cos(),
                        current.1 - h_r * start.to_radians().sin(),
                    );
                    let segments = ((sweep.abs() / 90.0).ceil() as usize).clamp(1, 16);
                    for segment in 0..segments {
                        let a0 = (start + sweep * segment as f64 / segments as f64).to_radians();
                        let a1 =
                            (start + sweep * (segment + 1) as f64 / segments as f64).to_radians();
                        let k = 4.0 / 3.0 * ((a1 - a0) / 4.0).tan();
                        let at = |angle: f64| {
                            (center.0 + w_r * angle.cos(), center.1 + h_r * angle.sin())
                        };
                        let tangent = |angle: f64| (-w_r * angle.sin(), h_r * angle.cos());
                        let (x0, y0) = at(a0);
                        let (x1, y1) = at(a1);
                        let (tx0, ty0) = tangent(a0);
                        let (tx1, ty1) = tangent(a1);
                        commands.push(ShapePathCommand::Cubic {
                            cp1x: x0 + k * tx0,
                            cp1y: y0 + k * ty0,
                            cp2x: x1 - k * tx1,
                            cp2y: y1 - k * ty1,
                            x: x1,
                            y: y1,
                        });
                        current = (x1, y1);
                    }
                }
                "close" => commands.push(ShapePathCommand::Close),
                _ => return None,
            }
        }
    }
    (!commands.is_empty()).then_some(commands)
}

fn line_of(sp_pr: Option<&Element>, theme: &Theme) -> Option<ShapeLine> {
    let ln = sp_pr?.child("ln")?;
    if ln.child("noFill").is_some() {
        return None;
    }
    let color = ln
        .child("solidFill")
        .and_then(|fill| color_of(fill, theme))?;
    let arrow = |name: &str| {
        ln.child(name)
            .and_then(|end| end.attribute_local("type"))
            .is_some_and(|kind| kind != "none")
    };
    Some(ShapeLine {
        color,
        width_pt: ln
            .attribute_local("w")
            .and_then(|w| w.parse::<f64>().ok())
            .map_or(0.75, |w| w / 12_700.0),
        dash: ln
            .child("prstDash")
            .and_then(|dash| dash.attribute_local("val"))
            .filter(|val| *val != "solid")
            .map(str::to_owned),
        head_arrow: arrow("headEnd"),
        tail_arrow: arrow("tailEnd"),
    })
}

fn style_ref_color(style: Option<&Element>, name: &str, theme: &Theme) -> Option<String> {
    let reference = style?.child(name)?;
    let idx: u32 = reference.attribute_local("idx")?.parse().ok()?;
    if idx == 0 {
        return None;
    }
    color_of(reference, theme)
}

/// The first color child of a fill-like element, resolved to `#rrggbb`.
fn color_of(parent: &Element, theme: &Theme) -> Option<String> {
    let node = parent.child_elements().find(|child| {
        matches!(
            child.local_name(),
            "srgbClr" | "sysClr" | "schemeClr" | "scrgbClr" | "prstClr"
        )
    })?;
    let base = match node.local_name() {
        "srgbClr" => node.attribute_local("val").map(str::to_owned),
        "sysClr" => node.attribute_local("lastClr").map(str::to_owned),
        "schemeClr" => scheme_color(node.attribute_local("val")?, theme),
        "scrgbClr" => {
            let channel = |name: &str| {
                node.attribute_local(name)
                    .and_then(|v| v.parse::<f64>().ok())
                    .map_or(0.0, |v| (v / 100_000.0).clamp(0.0, 1.0))
            };
            Some(format!(
                "{:02x}{:02x}{:02x}",
                (channel("r") * 255.0).round() as u8,
                (channel("g") * 255.0).round() as u8,
                (channel("b") * 255.0).round() as u8
            ))
        }
        _ => None,
    }?;
    let (mut r, mut g, mut b) = parse_hex(&base)?;
    let mut alpha = 1.0;
    for transform in node.child_elements() {
        let value = transform
            .attribute_local("val")
            .and_then(|v| v.parse::<f64>().ok())
            .map_or(0.0, |v| v / 100_000.0);
        match transform.local_name() {
            "tint" => {
                r += (1.0 - r) * value;
                g += (1.0 - g) * value;
                b += (1.0 - b) * value;
            }
            "shade" => {
                r *= value;
                g *= value;
                b *= value;
            }
            "lumMod" => {
                let (h, s, l) = rgb_to_hsl(r, g, b);
                (r, g, b) = hsl_to_rgb(h, s, (l * value).clamp(0.0, 1.0));
            }
            "lumOff" => {
                let (h, s, l) = rgb_to_hsl(r, g, b);
                (r, g, b) = hsl_to_rgb(h, s, (l + value).clamp(0.0, 1.0));
            }
            "alpha" => alpha = value.clamp(0.0, 1.0),
            _ => {}
        }
    }
    if alpha < 1.0 {
        return Some(format!(
            "#{:02x}{:02x}{:02x}{:02x}",
            (r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (b.clamp(0.0, 1.0) * 255.0).round() as u8,
            (alpha * 255.0).round() as u8
        ));
    }
    Some(format!(
        "#{:02x}{:02x}{:02x}",
        (r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (b.clamp(0.0, 1.0) * 255.0).round() as u8
    ))
}

fn scheme_color(name: &str, theme: &Theme) -> Option<String> {
    let pos = match name {
        "dk1" | "tx1" => 0,
        "lt1" | "bg1" => 1,
        "dk2" | "tx2" => 2,
        "lt2" | "bg2" => 3,
        "accent1" => 4,
        "accent2" => 5,
        "accent3" => 6,
        "accent4" => 7,
        "accent5" => 8,
        "accent6" => 9,
        "hlink" => 10,
        "folHlink" => 11,
        _ => return None,
    };
    theme.colors.get(pos).cloned()
}

fn parse_hex(hex: &str) -> Option<(f64, f64, f64)> {
    let hex = hex.trim_start_matches('#');
    if hex.len() != 6 && hex.len() != 8 {
        return None;
    }
    let channel = |range: std::ops::Range<usize>| {
        u8::from_str_radix(hex.get(range)?, 16)
            .ok()
            .map(|v| f64::from(v) / 255.0)
    };
    Some((channel(0..2)?, channel(2..4)?, channel(4..6)?))
}

fn average(colors: &[String]) -> Option<String> {
    if colors.is_empty() {
        return None;
    }
    let (mut r, mut g, mut b, mut a) = (0.0, 0.0, 0.0, 0.0);
    for color in colors {
        let (cr, cg, cb) = parse_hex(color)?;
        r += cr;
        g += cg;
        b += cb;
        a += color
            .strip_prefix('#')
            .filter(|hex| hex.len() == 8)
            .and_then(|hex| u8::from_str_radix(&hex[6..8], 16).ok())
            .map_or(1.0, |alpha| f64::from(alpha) / 255.0);
    }
    let n = colors.len() as f64;
    if a / n < 1.0 {
        return Some(format!(
            "#{:02x}{:02x}{:02x}{:02x}",
            (r / n * 255.0).round() as u8,
            (g / n * 255.0).round() as u8,
            (b / n * 255.0).round() as u8,
            (a / n * 255.0).round() as u8
        ));
    }
    Some(format!(
        "#{:02x}{:02x}{:02x}",
        (r / n * 255.0).round() as u8,
        (g / n * 255.0).round() as u8,
        (b / n * 255.0).round() as u8
    ))
}

fn rgb_to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f64::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, s, l)
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    if s.abs() < f64::EPSILON {
        return (l, l, l);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let channel = |mut t: f64| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (channel(h + 1.0 / 3.0), channel(h), channel(h - 1.0 / 3.0))
}

fn paragraphs(body: &Element, theme: &Theme) -> Vec<ShapeParagraph> {
    body.child_elements()
        .filter(|p| p.local_name() == "p")
        .take(MAX_PARAGRAPHS)
        .map(|p| {
            let p_pr = p.child("pPr");
            let def_rpr = p_pr.and_then(|pr| pr.child("defRPr"));
            let mut runs = Vec::new();
            for child in p.child_elements() {
                if runs.len() >= MAX_RUNS {
                    break;
                }
                match child.local_name() {
                    "r" | "fld" => {
                        let text = child
                            .child("t")
                            .map(|t| t.text_content())
                            .unwrap_or_default();
                        if !text.is_empty() {
                            runs.push(run(text, child.child("rPr"), def_rpr, theme));
                        }
                    }
                    "br" => runs.push(ShapeTextRun {
                        text: "\n".into(),
                        size_pt: 11.0,
                        bold: false,
                        italic: false,
                        color: None,
                        font_family: None,
                    }),
                    _ => {}
                }
            }
            ShapeParagraph {
                align: p_pr
                    .and_then(|pr| pr.attribute_local("algn"))
                    .map(str::to_owned),
                runs,
            }
        })
        .collect()
}

fn run(
    text: String,
    r_pr: Option<&Element>,
    def_rpr: Option<&Element>,
    theme: &Theme,
) -> ShapeTextRun {
    let attr = |name: &str| {
        r_pr.and_then(|pr| pr.attribute_local(name))
            .or_else(|| def_rpr.and_then(|pr| pr.attribute_local(name)))
    };
    let flag = |name: &str| attr(name).is_some_and(|v| matches!(v, "1" | "true"));
    ShapeTextRun {
        text,
        size_pt: attr("sz")
            .and_then(|sz| sz.parse::<f64>().ok())
            .map_or(11.0, |sz| sz / 100.0),
        bold: flag("b"),
        italic: flag("i"),
        color: r_pr
            .and_then(|pr| pr.child("solidFill"))
            .and_then(|fill| color_of(fill, theme)),
        font_family: r_pr
            .and_then(|pr| pr.child("latin"))
            .and_then(|latin| latin.attribute_local("typeface"))
            .filter(|face| !face.starts_with('+'))
            .map(str::to_owned),
    }
}

impl PreservedPackage {
    /// [`sheet_shapes`] of source sheet `index`.
    pub fn source_sheet_shapes(&self, index: usize, theme: &Theme) -> Vec<SheetShape> {
        self.source_sheet_part(index)
            .map_or_else(Vec::new, |path| sheet_shapes(&self.parts, path, theme))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheme_shade_resolves_against_theme() {
        let parts = vec![
            (
                "xl/worksheets/sheet1.xml".into(),
                br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><drawing r:id="rId1"/></worksheet>"#.to_vec(),
            ),
            (
                "xl/worksheets/_rels/sheet1.xml.rels".into(),
                br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing" Target="../drawings/drawing1.xml"/></Relationships>"#.to_vec(),
            ),
            (
                "xl/drawings/drawing1.xml".into(),
                br#"<xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><xdr:twoCellAnchor><xdr:from><xdr:col>0</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>0</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from><xdr:to><xdr:col>2</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>3</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:to><xdr:sp><xdr:nvSpPr><xdr:cNvPr id="2" name="Decision"/></xdr:nvSpPr><xdr:spPr><a:prstGeom prst="flowChartDecision"><a:avLst/></a:prstGeom><a:solidFill><a:schemeClr val="accent1"><a:shade val="50000"/></a:schemeClr></a:solidFill><a:ln w="19050"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:tailEnd type="triangle"/></a:ln></xdr:spPr><xdr:txBody><a:bodyPr anchor="ctr"/><a:p><a:pPr algn="ctr"/><a:r><a:rPr sz="1200" b="1"/><a:t>Yes?</a:t></a:r></a:p></xdr:txBody></xdr:sp></xdr:twoCellAnchor></xdr:wsDr>"#.to_vec(),
            ),
        ];
        let shapes = sheet_shapes(&parts, "xl/worksheets/sheet1.xml", &Theme::default());
        assert_eq!(shapes.len(), 1);
        let shape = &shapes[0];
        assert_eq!(shape.preset, "flowChartDecision");
        assert_eq!(shape.fill.as_deref(), Some("#223962"));
        let line = shape.line.as_ref().unwrap();
        assert_eq!(line.color, "#ff0000");
        assert_eq!(line.width_pt, 1.5);
        assert!(line.tail_arrow);
        assert_eq!(shape.paragraphs[0].runs[0].text, "Yes?");
        assert_eq!(shape.paragraphs[0].runs[0].size_pt, 12.0);
        assert!(shape.paragraphs[0].runs[0].bold);
    }

    #[test]
    fn gradient_alpha_and_custom_geometry_resolve() {
        let drawing = |sp_pr: &str| {
            vec![
                (
                    "xl/worksheets/sheet1.xml".into(),
                    br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><drawing r:id="rId1"/></worksheet>"#.to_vec(),
                ),
                (
                    "xl/worksheets/_rels/sheet1.xml.rels".into(),
                    br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing" Target="../drawings/drawing1.xml"/></Relationships>"#.to_vec(),
                ),
                (
                    "xl/drawings/drawing1.xml".into(),
                    format!(
                        r#"<xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><xdr:oneCellAnchor><xdr:from><xdr:col>0</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>0</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from><xdr:ext cx="952500" cy="476250"/><xdr:sp><xdr:nvSpPr><xdr:cNvPr id="2" name="Freeform"/></xdr:nvSpPr><xdr:spPr>{sp_pr}</xdr:spPr></xdr:sp></xdr:oneCellAnchor></xdr:wsDr>"#
                    )
                    .into_bytes(),
                ),
            ]
        };
        let shapes = sheet_shapes(
            &drawing(
                r#"<a:custGeom><a:gdLst><a:gd name="mid" fmla="val 100"/></a:gdLst><a:pathLst><a:path w="200" h="100"><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="mid" y="100"/></a:lnTo><a:lnTo><a:pt x="200" y="0"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom><a:gradFill><a:gsLst><a:gs pos="100000"><a:srgbClr val="0000FF"/></a:gs><a:gs pos="0"><a:srgbClr val="FF0000"><a:alpha val="50000"/></a:srgbClr></a:gs></a:gsLst><a:lin ang="5400000"/></a:gradFill>"#,
            ),
            "xl/worksheets/sheet1.xml",
            &Theme::default(),
        );
        assert_eq!(shapes.len(), 1);
        let shape = &shapes[0];
        let gradient = shape.gradient.as_ref().unwrap();
        assert_eq!(gradient.angle_deg, 90.0);
        assert_eq!(gradient.stops[0].color, "#ff000080");
        assert_eq!(gradient.stops[1].color, "#0000ff");
        assert_eq!(
            shape.custom_path.as_deref(),
            Some(
                [
                    ShapePathCommand::Move { x: 0.0, y: 0.0 },
                    ShapePathCommand::Line { x: 0.5, y: 1.0 },
                    ShapePathCommand::Line { x: 1.0, y: 0.0 },
                    ShapePathCommand::Close,
                ]
                .as_slice()
            )
        );
    }
}
