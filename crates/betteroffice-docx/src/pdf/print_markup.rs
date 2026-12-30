use std::collections::HashMap;

use docx_layout::display_list::{
    CommentAuthorExtra, CommentReplyExtra, CommentThreadExtra, DecoKind, DisplayList, Primitive,
    apply_comment_extras,
};
use docx_layout::pdf::{PrintMarkup, PrintMarkupAnchor, PrintMarkupComment};
use docx_parse::document::get_paragraph_text;

use crate::Document;

const AUTHOR_PALETTE: [&str; 23] = [
    "#d13438", "#0078d4", "#881798", "#498205", "#e3008c", "#8764b8", "#038387", "#986f0b",
    "#5c2e91", "#cc3595", "#7160e8", "#6d5700", "#cf0f1f", "#4e6aed", "#b146c2", "#394146",
    "#0b6a0b", "#ca5010", "#750b1c", "#5d5a58", "#69797e", "#005b70", "#8e562e",
];
const UNKNOWN_AUTHOR_COLOR: &str = "#5d5a58";

/// Builds the print-markup state and a display list with the comment extras
/// applied, or `None` when markup does not print: no anchored comment, or a
/// landscape section anywhere in the document.
pub(super) fn print_markup(
    document: &Document,
    list: &DisplayList,
) -> Option<(PrintMarkup, DisplayList)> {
    let model = document.model();
    let comments = model.body.comments.as_deref().unwrap_or_default();
    if comments.is_empty() {
        return None;
    }
    let landscape_section = model
        .body
        .sections
        .iter()
        .flatten()
        .any(|section| section.properties.orientation.as_deref() == Some("landscape"))
        || model
            .body
            .final_section_properties
            .as_ref()
            .is_some_and(|properties| properties.orientation.as_deref() == Some("landscape"));
    let landscape_page = list
        .pages
        .iter()
        .any(|page| page.width.as_f64().unwrap_or(0.0) > page.height.as_f64().unwrap_or(0.0));
    if landscape_section || landscape_page {
        return None;
    }

    let anchors = comment_anchors(list);
    let known: std::collections::HashSet<i64> =
        comments.iter().map(|comment| comment.id as i64).collect();
    if !anchors
        .iter()
        .any(|anchor| known.contains(&anchor.comment_id))
    {
        return None;
    }

    let mut slots: HashMap<String, usize> = HashMap::new();
    let mut markup_comments = Vec::new();
    let mut authors = Vec::new();
    let mut threads = Vec::new();
    let mut resolved = Vec::new();
    let text_of = |comment: &docx_parse::Comment| {
        comment
            .content
            .iter()
            .map(get_paragraph_text)
            .collect::<Vec<_>>()
            .join("\n")
    };
    for comment in comments {
        let author = comment.author.trim();
        let color = if author.is_empty() || author == "Unknown" {
            UNKNOWN_AUTHOR_COLOR.to_owned()
        } else {
            let next = slots.len();
            let slot = *slots.entry(author.to_owned()).or_insert(next);
            AUTHOR_PALETTE[slot % AUTHOR_PALETTE.len()].to_owned()
        };
        let id = comment.id as i64;
        let is_resolved = comment.done == Some(true) || comment.status == "resolved";
        if is_resolved {
            resolved.push(id);
        }
        markup_comments.push(PrintMarkupComment {
            id,
            initials: comment.initials.clone(),
            text: text_of(comment),
            parent_id: comment.parent_id.map(|parent| parent as i64),
            resolved: is_resolved,
            color: color.clone(),
        });
        authors.push(CommentAuthorExtra {
            id: Some(id.to_string()),
            name: None,
            palette_index: None,
            color: Some(color),
        });
        let replies = comments
            .iter()
            .filter(|reply| reply.parent_id == Some(comment.id))
            .map(|reply| CommentReplyExtra {
                author_name: Some(reply.author.clone()),
                date: reply.date.clone(),
                text: Some(text_of(reply)),
            })
            .collect();
        threads.push(CommentThreadExtra {
            id: Some(id),
            author_id: comment.author_id.clone(),
            author_name: Some(comment.author.clone()),
            date: comment.date.clone(),
            text: Some(text_of(comment)),
            replies,
        });
    }

    let markup = PrintMarkup::new(markup_comments, anchors);
    if markup.is_empty() {
        return None;
    }
    let mut list = list.clone();
    apply_comment_extras(&mut list, &resolved, &authors, &threads);
    Some((markup, list))
}

fn comment_anchors(list: &DisplayList) -> Vec<PrintMarkupAnchor> {
    let mut anchors = Vec::new();
    for (index, page) in list.pages.iter().enumerate() {
        let regions = std::iter::once(&page.primitives)
            .chain(page.header.iter().map(|region| &region.primitives))
            .chain(page.footer.iter().map(|region| &region.primitives))
            .chain(
                page.note_areas
                    .iter()
                    .flat_map(|area| [&area.separator_primitives, &area.primitives]),
            );
        for primitives in regions {
            for primitive in primitives {
                let Primitive::Decoration(decoration) = primitive else {
                    continue;
                };
                if decoration.deco != DecoKind::CommentRange {
                    continue;
                }
                let Some(ids) = &decoration.attrs.comment_ids else {
                    continue;
                };
                for id in ids {
                    if let Ok(id) = id.parse::<f64>() {
                        anchors.push(PrintMarkupAnchor {
                            comment_id: id as i64,
                            page: index as u32,
                            x: decoration.x.as_f64().unwrap_or(0.0) as f32,
                            y: decoration.y.as_f64().unwrap_or(0.0) as f32,
                            w: decoration.w.as_f64().unwrap_or(0.0) as f32,
                            h: decoration.h.as_f64().unwrap_or(0.0) as f32,
                        });
                    }
                }
            }
        }
    }
    anchors
}
