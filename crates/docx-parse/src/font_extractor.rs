//! Port of `packages/docx/src/utils/fontExtractor.ts` over the open-record
//! document model (`serde_json::Value`). Header/footer maps arrive as JSON
//! objects; iteration order cannot affect the sorted result. Non-array
//! child fields are treated as childless where JS would throw.

use serde_json::Value;

use crate::tracked_control::visit_tracked_control_content;

#[derive(Debug, Default)]
struct FontSet {
    fonts: Vec<String>,
}

impl FontSet {
    fn add(&mut self, font: &str) {
        if !self.fonts.iter().any(|existing| existing == font) {
            self.fonts.push(font.to_owned());
        }
    }

    fn sorted(&self) -> Vec<String> {
        let mut fonts = self.fonts.clone();
        fonts.sort_by(|a, b| {
            a.encode_utf16()
                .collect::<Vec<_>>()
                .cmp(&b.encode_utf16().collect::<Vec<_>>())
        });
        fonts
    }
}

fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|v| v != 0.0 && !v.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

fn children<'a>(node: &'a Value, key: &str) -> &'a [Value] {
    node.get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn add_truthy_string(node: &Value, key: &str, fonts: &mut FontSet) {
    if let Some(font) = node
        .get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        fonts.add(font);
    }
}

fn from_theme(theme: &Value, fonts: &mut FontSet) {
    let Some(scheme) = theme.get("fontScheme").filter(|v| truthy(Some(v))) else {
        return;
    };
    for key in ["majorFont", "minorFont"] {
        let Some(theme_font) = scheme.get(key).filter(|v| truthy(Some(v))) else {
            continue;
        };
        for slot in ["latin", "ea", "cs"] {
            add_truthy_string(theme_font, slot, fonts);
        }
        if let Some(record) = theme_font.get("fonts").and_then(Value::as_object) {
            for font in record.values() {
                if let Some(font) = font.as_str().filter(|s| !s.is_empty()) {
                    fonts.add(font);
                }
            }
        }
    }
}

fn from_text_formatting(formatting: &Value, fonts: &mut FontSet) {
    let Some(family) = formatting.get("fontFamily").filter(|v| truthy(Some(v))) else {
        return;
    };
    for slot in ["ascii", "hAnsi", "eastAsia", "cs"] {
        add_truthy_string(family, slot, fonts);
    }
}

fn from_paragraph_formatting(formatting: &Value, fonts: &mut FontSet) {
    if let Some(run_properties) = formatting.get("runProperties").filter(|v| truthy(Some(v))) {
        from_text_formatting(run_properties, fonts);
    }
}

fn from_styles(styles: &Value, fonts: &mut FontSet) {
    if let Some(defaults) = styles.get("docDefaults").filter(|v| truthy(Some(v))) {
        if let Some(r_pr) = defaults.get("rPr").filter(|v| truthy(Some(v))) {
            from_text_formatting(r_pr, fonts);
        }
        if let Some(p_pr) = defaults.get("pPr").filter(|v| truthy(Some(v))) {
            from_paragraph_formatting(p_pr, fonts);
        }
    }
    for style in children(styles, "styles") {
        if let Some(r_pr) = style.get("rPr").filter(|v| truthy(Some(v))) {
            from_text_formatting(r_pr, fonts);
        }
        if let Some(p_pr) = style.get("pPr").filter(|v| truthy(Some(v))) {
            from_paragraph_formatting(p_pr, fonts);
        }
    }
}

fn from_run(run: &Value, fonts: &mut FontSet) {
    if let Some(formatting) = run.get("formatting").filter(|v| truthy(Some(v))) {
        from_text_formatting(formatting, fonts);
    }
}

fn node_type(node: &Value) -> Option<&str> {
    node.get("type").and_then(Value::as_str)
}

fn from_paragraph_content(content: &Value, fonts: &mut FontSet) {
    match node_type(content) {
        Some("run") => from_run(content, fonts),
        Some("hyperlink") => {
            for child in children(content, "children") {
                if node_type(child) == Some("run") {
                    from_run(child, fonts);
                }
            }
            visit_tracked(content, fonts);
        }
        Some("inlineSdt" | "insertion" | "deletion" | "moveFrom" | "moveTo") => {
            visit_tracked(content, fonts);
        }
        Some("simpleField" | "complexField") => {
            if content.get("content").is_some() {
                for item in children(content, "content") {
                    if node_type(item) == Some("run") {
                        from_run(item, fonts);
                    }
                }
            }
            if content.get("fieldResult").is_some() {
                for run in children(content, "fieldResult") {
                    from_run(run, fonts);
                }
            }
            visit_tracked(content, fonts);
        }
        _ => {}
    }
}

fn visit_tracked(content: &Value, fonts: &mut FontSet) {
    let mut found = Vec::new();
    visit_tracked_control_content(content, false, false, &mut |node| {
        if node_type(node) == Some("run") {
            found.push(node.clone());
        }
    });
    for run in &found {
        from_run(run, fonts);
    }
}

fn from_block(block: &Value, fonts: &mut FontSet) {
    match node_type(block) {
        Some("paragraph") => {
            if let Some(formatting) = block.get("formatting").filter(|v| truthy(Some(v))) {
                from_paragraph_formatting(formatting, fonts);
            }
            for item in children(block, "content") {
                from_paragraph_content(item, fonts);
            }
        }
        Some("table") => {
            for row in children(block, "rows") {
                for cell in children(row, "cells") {
                    for inner in children(cell, "content") {
                        from_block(inner, fonts);
                    }
                }
            }
        }
        _ => {}
    }
}

fn from_blocks(node: &Value, fonts: &mut FontSet) {
    for block in children(node, "content") {
        from_block(block, fonts);
    }
}

fn package_of(doc: &Value) -> &Value {
    doc.get("package").unwrap_or(&Value::Null)
}

pub fn extract_fonts(doc: &Value) -> Vec<String> {
    let pkg = package_of(doc);
    let mut fonts = FontSet::default();
    if let Some(theme) = pkg.get("theme").filter(|v| truthy(Some(v))) {
        from_theme(theme, &mut fonts);
    }
    if let Some(styles) = pkg.get("styles").filter(|v| truthy(Some(v))) {
        from_styles(styles, &mut fonts);
    }
    if let Some(document) = pkg.get("document").filter(|v| truthy(Some(v))) {
        from_blocks(document, &mut fonts);
    }
    for key in ["headers", "footers"] {
        if let Some(map) = pkg.get(key).and_then(Value::as_object) {
            for header_footer in map.values() {
                from_blocks(header_footer, &mut fonts);
            }
        }
    }
    for key in ["footnotes", "endnotes"] {
        for note in children(pkg, key) {
            from_blocks(note, &mut fonts);
        }
    }
    fonts.sorted()
}

pub fn extract_fonts_from_package(pkg: &Value) -> Vec<String> {
    let mut fonts = FontSet::default();
    if let Some(theme) = pkg.get("theme").filter(|v| truthy(Some(v))) {
        from_theme(theme, &mut fonts);
    }
    if let Some(styles) = pkg.get("styles").filter(|v| truthy(Some(v))) {
        from_styles(styles, &mut fonts);
    }
    if let Some(font_table) = pkg.get("fontTable").filter(|v| truthy(Some(v))) {
        for font_info in children(font_table, "fonts") {
            add_truthy_string(font_info, "name", &mut fonts);
        }
    }
    if let Some(document) = pkg.get("document").filter(|v| truthy(Some(v))) {
        from_blocks(document, &mut fonts);
    }
    fonts.sorted()
}

pub struct FontSummary {
    pub fonts: Vec<String>,
    pub theme_fonts: Vec<String>,
    pub style_fonts: Vec<String>,
    pub body_fonts: Vec<String>,
}

pub fn get_font_summary(doc: &Value) -> FontSummary {
    let pkg = package_of(doc);
    let mut theme_fonts = FontSet::default();
    let mut style_fonts = FontSet::default();
    let mut body_fonts = FontSet::default();
    if let Some(theme) = pkg.get("theme").filter(|v| truthy(Some(v))) {
        from_theme(theme, &mut theme_fonts);
    }
    if let Some(styles) = pkg.get("styles").filter(|v| truthy(Some(v))) {
        from_styles(styles, &mut style_fonts);
    }
    if let Some(document) = pkg.get("document").filter(|v| truthy(Some(v))) {
        from_blocks(document, &mut body_fonts);
    }
    let mut all = FontSet::default();
    for font in theme_fonts
        .fonts
        .iter()
        .chain(&style_fonts.fonts)
        .chain(&body_fonts.fonts)
    {
        all.add(font);
    }
    FontSummary {
        fonts: all.sorted(),
        theme_fonts: theme_fonts.sorted(),
        style_fonts: style_fonts.sorted(),
        body_fonts: body_fonts.sorted(),
    }
}
