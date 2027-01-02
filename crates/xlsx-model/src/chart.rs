//! charts anchored to a worksheet: where the drawing pins them to the grid and
//! which ranges their `c:f` references name.

use serde::{Deserialize, Serialize};

use crate::addr::{ColId, RowId};

/// which slot a `c:f` reference came from. informational — every slot remaps
/// the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChartRefKind {
    /// `c:ser/c:tx`, the series name.
    SeriesName,
    /// `c:ser/c:cat` or `c:ser/c:xVal`.
    Categories,
    /// `c:ser/c:val` or `c:ser/c:yVal`.
    Values,
    /// `c:ser/c:bubbleSize`.
    BubbleSize,
    /// a chart or axis title.
    Title,
    /// a data-label range.
    DataLabels,
    /// any other `c:f` in the part.
    Other,
}

/// one `c:f` in a chart part, addressed by its document order within it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartRef {
    pub kind: ChartRefKind,
    pub formula: String,
}

/// a grid-anchored corner: a cell plus an EMU offset into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnchorCell {
    pub col: ColId,
    pub col_off: i64,
    pub row: RowId,
    pub row_off: i64,
}

/// an EMU size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AnchorExtent {
    pub cx: i64,
    pub cy: i64,
}

/// an EMU position measured from the sheet origin, independent of the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AnchorPos {
    pub x: i64,
    pub y: i64,
}

/// `xdr:twoCellAnchor/@editAs` — how the shape follows a grid edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AnchorEditAs {
    /// move and size with cells; the schema default.
    #[default]
    TwoCell,
    /// move with cells, keep the size.
    OneCell,
    /// neither move nor size.
    Absolute,
}

impl AnchorEditAs {
    pub fn from_sml(value: &str) -> Option<Self> {
        match value {
            "twoCell" => Some(Self::TwoCell),
            "oneCell" => Some(Self::OneCell),
            "absolute" => Some(Self::Absolute),
            _ => None,
        }
    }

    pub fn as_sml(&self) -> &'static str {
        match self {
            Self::TwoCell => "twoCell",
            Self::OneCell => "oneCell",
            Self::Absolute => "absolute",
        }
    }
}

/// how a drawing pins a chart to the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ChartAnchor {
    /// both corners ride the grid; `edit_as` decides whether the second one
    /// actually follows an edit.
    TwoCell {
        from: AnchorCell,
        to: AnchorCell,
        edit_as: AnchorEditAs,
    },
    /// the top-left corner rides the grid, the size is fixed.
    OneCell {
        from: AnchorCell,
        extent: AnchorExtent,
    },
    /// pinned to the sheet, not the grid.
    Absolute {
        pos: AnchorPos,
        extent: AnchorExtent,
    },
}

impl ChartAnchor {
    /// the grid-anchored top-left corner, absent for an absolute anchor.
    pub fn from_cell(&self) -> Option<AnchorCell> {
        match self {
            Self::TwoCell { from, .. } | Self::OneCell { from, .. } => Some(*from),
            Self::Absolute { .. } => None,
        }
    }

    /// how this anchor reacts to a grid edit.
    pub fn edit_as(&self) -> AnchorEditAs {
        match self {
            Self::TwoCell { edit_as, .. } => *edit_as,
            Self::OneCell { .. } => AnchorEditAs::OneCell,
            Self::Absolute { .. } => AnchorEditAs::Absolute,
        }
    }
}

/// a chart part hanging off a worksheet through a drawing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetChart {
    /// package path of the `c:chartSpace` part.
    pub part: String,
    /// package path of the `xdr:wsDr` part that anchors it.
    pub drawing: String,
    /// document-order index of the anchor within that drawing part.
    pub anchor_index: usize,
    pub anchor: ChartAnchor,
    /// every `c:f` in the chart part, in document order.
    pub refs: Vec<ChartRef>,
    #[doc(hidden)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_xml: Option<String>,
}

impl SheetChart {
    /// What addresses this frame: the drawing part and the anchor in it. The
    /// chart part cannot, because two anchors may share one.
    pub fn frame_id(&self) -> String {
        format!("{}#{}", self.drawing, self.anchor_index)
    }

    /// Whether both name the same drawing anchor.
    pub fn is_same_frame(&self, other: &Self) -> bool {
        self.drawing == other.drawing && self.anchor_index == other.anchor_index
    }

    /// Whether this is the frame an op recorded when it saw `part` at `from`.
    /// A frame id is an ordinal, and a drawing that gained, lost or reordered
    /// an anchor renumbers it, so the id alone cannot say.
    pub fn is_recorded_frame(&self, part: &str, from: ChartAnchor) -> bool {
        self.part == part && self.anchor == from
    }
}

/// `a:srcRect` insets in thousandths of a percent of the image; a negative
/// inset pads the image instead of cropping it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PictureCrop {
    pub left: i64,
    pub top: i64,
    pub right: i64,
    pub bottom: i64,
}

/// a raster picture (`xdr:pic`) a worksheet drawing anchors. Not held by the
/// sheet: read from the source package when a frame is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetPicture {
    /// package path of the image part the blip embeds.
    pub media: String,
    /// package path of the `xdr:wsDr` part that anchors it.
    pub drawing: String,
    /// position among the drawing's anchors, as [`SheetChart::anchor_index`]
    /// counts them; the drawing stacks its anchors in this order.
    pub anchor_index: usize,
    pub anchor: ChartAnchor,
    pub crop: PictureCrop,
}

/// A shape outline as authored; width in points.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeLine {
    pub color: String,
    pub width_pt: f64,
    /// `a:prstDash` value (`dash`, `dot`, ...); `None` is solid.
    pub dash: Option<String>,
    pub head_arrow: bool,
    pub tail_arrow: bool,
}

/// One stop of a shape gradient fill; color resolved to `#rrggbb` or
/// `#rrggbbaa`, position a fraction along the gradient vector.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeGradientStop {
    pub position: f64,
    pub color: String,
}

/// A linear gradient fill (`a:gradFill` with `a:lin`); the angle is degrees
/// clockwise from the shape's left-to-right axis.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeGradient {
    pub angle_deg: f64,
    pub stops: Vec<ShapeGradientStop>,
}

/// One command of a custom geometry path (`a:custGeom`), in fractions of the
/// shape frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShapePathCommand {
    Move {
        x: f64,
        y: f64,
    },
    Line {
        x: f64,
        y: f64,
    },
    Quad {
        cpx: f64,
        cpy: f64,
        x: f64,
        y: f64,
    },
    Cubic {
        cp1x: f64,
        cp1y: f64,
        cp2x: f64,
        cp2y: f64,
        x: f64,
        y: f64,
    },
    Close,
}

/// One run of shape text; color resolved to `#rrggbb`.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeTextRun {
    pub text: String,
    pub size_pt: f64,
    pub bold: bool,
    pub italic: bool,
    pub color: Option<String>,
    pub font_family: Option<String>,
}

/// One paragraph of shape text; `align` is the DrawingML `algn` value.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeParagraph {
    pub align: Option<String>,
    pub runs: Vec<ShapeTextRun>,
}

/// An autoshape or connector (`xdr:sp` / `xdr:cxnSp`) a worksheet drawing
/// anchors. Not held by the sheet: read from the source package when a frame
/// is drawn, like [`SheetPicture`]. Colors are resolved against the workbook
/// theme at read time.
#[derive(Debug, Clone, PartialEq)]
pub struct SheetShape {
    pub drawing: String,
    pub anchor_index: usize,
    pub anchor: ChartAnchor,
    /// `a:prstGeom` preset name; `line` for a connector without geometry.
    pub preset: String,
    /// Guide adjustments as fractions (ECMA-376 value / 100000).
    pub adjustments: Vec<(String, f64)>,
    pub flip_h: bool,
    pub flip_v: bool,
    pub rotation_deg: f64,
    /// Resolved fill `#rrggbb` (or `#rrggbbaa`); `None` paints no fill. A
    /// gradient fill keeps its stops' average here for solid painters.
    pub fill: Option<String>,
    /// Linear gradient fill, when the shape authors one.
    pub gradient: Option<ShapeGradient>,
    /// Custom geometry path; replaces the preset when present.
    pub custom_path: Option<Vec<ShapePathCommand>>,
    pub line: Option<ShapeLine>,
    pub paragraphs: Vec<ShapeParagraph>,
    /// `a:bodyPr` vertical anchor: `t`, `ctr`, or `b`.
    pub text_anchor: Option<String>,
    pub connector: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum ChartEdit {
    SetChartTitle {
        #[serde(deserialize_with = "Option::deserialize")]
        title: Option<String>,
    },
    SetSeries {
        series: usize,
        #[serde(default)]
        name: Option<ChartSeriesName>,
        #[serde(default)]
        categories: Option<String>,
        #[serde(default)]
        values: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum ChartSeriesName {
    Literal {
        text: String,
    },
    Reference {
        #[serde(rename = "ref")]
        reference: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartMetadata {
    #[serde(rename = "type")]
    pub chart_type: String,
    pub title: Option<String>,
    /// a title element without text of its own, which Excel fills in.
    pub auto_title: bool,
    pub rich_title: bool,
    pub series: Vec<ChartSeriesInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartSeriesInfo {
    pub index: usize,
    pub name: Option<String>,
    pub name_ref: Option<String>,
    pub category_ref: Option<String>,
    pub value_ref: Option<String>,
}
