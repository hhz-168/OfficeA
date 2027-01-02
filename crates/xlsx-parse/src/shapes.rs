//! The autoshapes and connectors a sheet's drawings anchor, as a frame draws them.

use xlsx_model::{ShapeLine, ShapeParagraph, ShapeTextRun, SheetShape, Theme};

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
    let fill = fill_of(sp_pr, theme).unwrap_or_else(|| style_ref_color(style, "fillRef", theme));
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
        line,
        paragraphs: tx_body.map_or_else(Vec::new, |body| paragraphs(body, theme)),
        text_anchor: tx_body
            .and_then(|body| body.child("bodyPr"))
            .and_then(|pr| pr.attribute_local("anchor"))
            .map(str::to_owned),
        connector,
    }
}

/// `Some(None)` is an authored no-fill; `None` leaves the style reference.
fn fill_of(sp_pr: Option<&Element>, theme: &Theme) -> Option<Option<String>> {
    let pr = sp_pr?;
    if pr.child("noFill").is_some() {
        return Some(None);
    }
    if let Some(fill) = pr.child("solidFill") {
        return Some(color_of(fill, theme));
    }
    if let Some(gradient) = pr.child("gradFill") {
        let stops: Vec<String> = gradient
            .child("gsLst")
            .map(|list| {
                list.child_elements()
                    .filter(|gs| gs.local_name() == "gs")
                    .filter_map(|gs| color_of(gs, theme))
                    .collect()
            })
            .unwrap_or_default();
        return Some(average(&stops));
    }
    None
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
            _ => {}
        }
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
    if hex.len() != 6 {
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
    let (mut r, mut g, mut b) = (0.0, 0.0, 0.0);
    for color in colors {
        let (cr, cg, cb) = parse_hex(color)?;
        r += cr;
        g += cg;
        b += cb;
    }
    let n = colors.len() as f64;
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
}
