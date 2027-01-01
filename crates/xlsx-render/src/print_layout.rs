use std::ops::ControlFlow;

use hashbrown::{HashMap, HashSet};
use xlsx_model::styles::{Fill, HAlign, Stylesheet};
use xlsx_model::value::CellValue;
use xlsx_model::workbook::Cell;
use xlsx_model::{CellRange, CellRef, MAX_COLS, MAX_ROWS, Sheet};
use xlsx_parse::{
    InspectionBudget, PageOrder as SourcePageOrder, PageOrientation, PreservedPackage,
    SheetPageSetup, SheetPrintRanges, SheetVisibility, SourceObject, SourceSheetKind,
    parse_print_ranges,
};

use crate::region::grow_to_drawings;
use crate::{
    GridGeometry, Margins, PageOrder, PaperSize, PrintLayoutInput, PrintScaling,
    paper_size_for_code, parse_paper_dimension,
};

pub fn select_print_worksheet(
    package: &PreservedPackage,
    requested: Option<usize>,
) -> Result<usize, &'static str> {
    let worksheet = |index| package.source_sheet_kind(index) == Some(SourceSheetKind::Worksheet);
    match requested {
        Some(index) if index >= package.source_sheet_count() => Err("sheet index is out of range"),
        Some(index) if !worksheet(index) => Err("selected sheet is not a worksheet"),
        Some(index) => Ok(index),
        None => (0..package.source_sheet_count())
            .find(|&index| {
                worksheet(index)
                    && package.source_sheet_visibility(index) == Some(SheetVisibility::Visible)
            })
            .ok_or("workbook has no visible worksheet"),
    }
}

/// The sheet's print areas and titles. Without a defined print area the
/// extent ends at the last printable cell (value, formula, visible fill or
/// border, merge, hyperlink) or drawing, so trailing cells carrying only
/// invisible formatting (a font or number format applied to a whole block)
/// add no blank pages; an empty sheet with no defined area prints nothing.
/// A defined area is kept as authored, and a sheet whose cells are all
/// invisibly formatted keeps its used range.
pub fn worksheet_print_ranges(
    package: &PreservedPackage,
    index: usize,
    sheet: &Sheet,
    styles: &Stylesheet,
    geometry: &GridGeometry,
) -> Result<SheetPrintRanges, String> {
    let mut drawings = Vec::new();
    let mut hidden_anchors = HashMap::<String, HashSet<usize>>::new();
    let mut limit = None;
    let _ = package.visit_source_sheet_objects(
        index,
        &mut InspectionBudget {
            nodes: u64::MAX,
            bytes: u64::MAX,
        },
        |object| {
            match object {
                SourceObject::Object(object) if !object.hidden => drawings.extend(object.anchor),
                SourceObject::Object(object) => {
                    if let Some(index) = object.anchor_index {
                        hidden_anchors
                            .entry(object.drawing)
                            .or_default()
                            .insert(index);
                    }
                }
                SourceObject::Limited(part) => limit = Some(part),
                SourceObject::Unreadable(_) => {}
            }
            ControlFlow::Continue(())
        },
    );
    if let Some(part) = limit {
        return Err(format!("drawing inspection limit exceeded in {part}"));
    }
    let used = sheet.used_range();
    let cells = match (used, printable_extent(sheet, styles, geometry)) {
        (Some(used), Some(printable)) => Some(CellRange::new(used.start, printable.end)),
        (used, _) => used,
    };
    let mut viewport = None;
    let charts = sheet.charts.iter().filter(|chart| {
        !hidden_anchors
            .get(&chart.drawing)
            .is_some_and(|anchors| anchors.contains(&chart.anchor_index))
    });
    grow_to_drawings(
        &mut viewport,
        geometry,
        charts.map(|chart| chart.anchor).chain(drawings),
        (0, 0),
        |_| true,
    );
    let drawn = viewport.map(|viewport| {
        CellRange::new(
            CellRef::new(
                geometry.row_at_y(viewport.y).min(MAX_ROWS - 1),
                geometry.col_at_x(viewport.x).min(MAX_COLS - 1),
            ),
            CellRef::new(
                geometry
                    .row_at_y((viewport.y + viewport.height).next_down())
                    .min(MAX_ROWS - 1),
                geometry
                    .col_at_x((viewport.x + viewport.width).next_down())
                    .min(MAX_COLS - 1),
            ),
        )
    });
    let extent = match (cells, drawn) {
        (Some(cells), Some(drawn)) => Some(CellRange::new(
            CellRef::new(
                cells.start.row.min(drawn.start.row),
                cells.start.col.min(drawn.start.col),
            ),
            CellRef::new(
                cells.end.row.max(drawn.end.row),
                cells.end.col.max(drawn.end.col),
            ),
        )),
        (cells, drawn) => cells.or(drawn),
    };
    let id = xlsx_model::SheetId(u32::try_from(index).map_err(|error| error.to_string())?);
    let mut ranges =
        parse_print_ranges(&package.original_workbook().defined_names, id, &sheet.name);
    if ranges.print_area.is_empty() {
        if let Some(extent) = extent {
            ranges.print_area.push(extent);
        }
    } else {
        for area in &mut ranges.print_area {
            if area.start.row == 0 && area.end.row == MAX_ROWS - 1 {
                area.end.row = extent.map_or(area.start.row, |extent| extent.end.row);
            }
            if area.start.col == 0 && area.end.col == MAX_COLS - 1 {
                area.end.col = extent.map_or(area.start.col, |extent| extent.end.col);
            }
        }
    }
    Ok(ranges)
}

fn printable_extent(
    sheet: &Sheet,
    styles: &Stylesheet,
    geometry: &GridGeometry,
) -> Option<CellRange> {
    let mut bounds: Option<CellRange> = None;
    let mut grow = |range: CellRange| {
        bounds = Some(match bounds {
            Some(bounds) => CellRange::new(
                CellRef::new(
                    bounds.start.row.min(range.start.row),
                    bounds.start.col.min(range.start.col),
                ),
                CellRef::new(
                    bounds.end.row.max(range.end.row),
                    bounds.end.col.max(range.end.col),
                ),
            ),
            None => range,
        });
    };
    for (at, cell) in sheet.iter_cells() {
        if printable_cell(cell, styles) {
            grow(CellRange::new(at, at));
        }
        if let Some(end_col) = text_spill_end_col(sheet, styles, geometry, at, cell) {
            grow(CellRange::new(at, CellRef::new(at.row, end_col)));
        }
    }
    for range in sheet
        .hyperlinks
        .iter()
        .map(|link| link.range)
        .chain(sheet.merges.iter().copied())
    {
        grow(range);
    }
    bounds
}

/// Last column a non-wrapping text cell spills into over blank neighbours,
/// which Excel prints even past the last valued column.
fn text_spill_end_col(
    sheet: &Sheet,
    styles: &Stylesheet,
    geometry: &GridGeometry,
    at: CellRef,
    cell: &Cell,
) -> Option<u32> {
    let CellValue::Text { value } = &cell.value else {
        return None;
    };
    if value.is_empty() || sheet.merges.iter().any(|range| range.contains(at)) {
        return None;
    }
    let alignment = cell.style.and_then(|style| styles.alignment_for(style));
    if alignment.is_some_and(|a| a.wrap_text || a.shrink_to_fit || a.text_rotation.is_some()) {
        return None;
    }
    let align = alignment.and_then(|a| a.h);
    if !matches!(
        align,
        None | Some(HAlign::General | HAlign::Left | HAlign::Center | HAlign::CenterContinuous)
    ) {
        return None;
    }
    let font = cell.style.and_then(|style| styles.font_for(style));
    let size_pt = font
        .and_then(|font| font.size_pt)
        .filter(|size| *size > 0.0)
        .unwrap_or(11.0);
    let bold = font.is_some_and(|font| font.bold);
    let text_px = value
        .lines()
        .map(|line| crate::wrap::estimate_text_width(line, size_pt))
        .fold(0.0_f32, f32::max)
        * if bold { 1.03 } else { 1.0 };
    let left = geometry.col_x(at.col);
    let right = geometry.col_x(at.col + 1);
    let indent_px = alignment
        .and_then(|a| a.indent)
        .map_or(0.0, |indent| indent as f32 * 12.0);
    let spill_right = if matches!(align, Some(HAlign::Center | HAlign::CenterContinuous)) {
        (left + right) / 2.0 + text_px / 2.0 + 2.0
    } else {
        left + 3.0 + indent_px + text_px + 2.0
    };
    if spill_right <= right {
        return None;
    }
    let end_col = geometry.col_at_x(spill_right.next_down()).min(MAX_COLS - 1);
    if end_col <= at.col {
        return None;
    }
    let blocked = (at.col + 1..=end_col).any(|col| {
        sheet
            .cell(CellRef::new(at.row, col))
            .is_some_and(|next| next.formula.is_some() || !matches!(next.value, CellValue::Empty))
    });
    (!blocked).then_some(end_col)
}

fn printable_cell(cell: &Cell, styles: &Stylesheet) -> bool {
    if cell.formula.is_some() {
        return true;
    }
    match &cell.value {
        CellValue::Empty => {}
        CellValue::Text { value } if value.is_empty() => {}
        _ => return true,
    }
    let Some(style) = cell.style else {
        return false;
    };
    if matches!(styles.fill_for(style), Some(fill) if *fill != Fill::None) {
        return true;
    }
    styles.border_for(style).is_some_and(|border| {
        border.left.is_some()
            || border.right.is_some()
            || border.top.is_some()
            || border.bottom.is_some()
    })
}

pub fn with_print_layout_input<T>(
    setup: &SheetPageSetup,
    ranges: &SheetPrintRanges,
    row_heights_pt: &[f64],
    col_widths_pt: &[f64],
    max_pages: usize,
    use_input: impl FnOnce(PrintLayoutInput<'_>) -> T,
) -> T {
    let row_breaks: Vec<_> = setup
        .row_breaks
        .iter()
        .filter(|brk| brk.manual)
        .map(|brk| brk.id)
        .collect();
    let col_breaks: Vec<_> = setup
        .col_breaks
        .iter()
        .filter(|brk| brk.manual)
        .map(|brk| brk.id)
        .collect();
    let margins = setup
        .margins
        .as_ref()
        .map_or(Margins::EXCEL_NORMAL, |margins| Margins {
            left: margins.left * 72.0,
            right: margins.right * 72.0,
            top: margins.top * 72.0,
            bottom: margins.bottom * 72.0,
            header: margins.header * 72.0,
            footer: margins.footer * 72.0,
        });
    let standard = setup
        .paper_size
        .and_then(paper_size_for_code)
        .unwrap_or(PaperSize::LETTER);
    use_input(PrintLayoutInput {
        paper: PaperSize {
            width_pt: setup
                .paper_width
                .as_deref()
                .and_then(parse_paper_dimension)
                .unwrap_or(standard.width_pt),
            height_pt: setup
                .paper_height
                .as_deref()
                .and_then(parse_paper_dimension)
                .unwrap_or(standard.height_pt),
        },
        orientation_landscape: setup.orientation == PageOrientation::Landscape,
        margins,
        scaling: if setup.fit_to_page {
            let (width_pages, height_pages) = setup.fit_dimensions();
            PrintScaling::FitTo {
                width_pages,
                height_pages,
            }
        } else {
            PrintScaling::Percent(setup.scale.unwrap_or(100))
        },
        row_heights_pt,
        col_widths_pt,
        areas: &ranges.print_area,
        title_rows: ranges.title_rows,
        title_cols: ranges.title_cols,
        row_breaks: &row_breaks,
        col_breaks: &col_breaks,
        page_order: match setup.page_order {
            SourcePageOrder::DownThenOver => PageOrder::DownThenOver,
            SourcePageOrder::OverThenDown => PageOrder::OverThenDown,
        },
        center_horizontally: setup.horizontal_centered,
        center_vertically: setup.vertical_centered,
        headings: setup.headings.then_some((33.0, 18.0)),
        max_pages,
    })
}
