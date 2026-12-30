use std::sync::{Arc, Mutex};

use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TrackedChangeAppearance {
    #[default]
    Default,
    Word,
}

impl<'de> Deserialize<'de> for TrackedChangeAppearance {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(if value.as_str() == Some("word") {
            Self::Word
        } else {
            Self::Default
        })
    }
}

impl TrackedChangeAppearance {
    pub(super) fn is_default(&self) -> bool {
        matches!(self, Self::Default)
    }

    pub(crate) fn is_word(&self) -> bool {
        matches!(self, Self::Word)
    }
}

/// Word's revision inks in assignment order: a fresh Word session gives the
/// first author it meets `#D13438`, the next `#0078D4`, and so on. The first
/// eight are measured from Word-printed PDFs; the rest continue the palette.
pub(crate) const AUTHOR_PALETTE: [&str; 23] = [
    "#D13438", "#0078D4", "#881798", "#498205", "#E3008C", "#8764B8", "#038387", "#986F0B",
    "#5C2E91", "#CC3595", "#7160E8", "#6D5700", "#CF0F1F", "#4E6AED", "#B146C2", "#394146",
    "#0B6A0B", "#CA5010", "#750B1C", "#5D5A58", "#69797E", "#005B70", "#8E562E",
];

pub(super) const MOVE_COLOR: &str = "#2C6234";

/// Authors met while lowering one render, in first-appearance order, so each
/// takes the next ink as Word assigns them. Cloning the render env shares the
/// registry across the stories of one render.
#[derive(Clone, Debug, Default)]
pub struct RevisionAuthors(Arc<Mutex<Vec<String>>>);

impl PartialEq for RevisionAuthors {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl RevisionAuthors {
    pub(super) fn color(&self, author: Option<&str>) -> &'static str {
        let Some(name) = author
            .map(str::trim)
            .filter(|name| !name.is_empty() && *name != "Unknown")
        else {
            return AUTHOR_PALETTE[0];
        };
        let mut authors = self.0.lock().unwrap_or_else(|error| error.into_inner());
        let slot = match authors.iter().position(|known| known == name) {
            Some(slot) => slot,
            None => {
                authors.push(name.to_owned());
                authors.len() - 1
            }
        };
        AUTHOR_PALETTE[slot % AUTHOR_PALETTE.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::{AUTHOR_PALETTE, RevisionAuthors};

    #[test]
    fn authors_take_word_inks_in_first_appearance_order() {
        let authors = RevisionAuthors::default();
        assert_eq!(authors.color(Some("Bea")), AUTHOR_PALETTE[0]);
        assert_eq!(authors.color(Some("Ada")), AUTHOR_PALETTE[1]);
        assert_eq!(authors.color(Some(" Bea ")), AUTHOR_PALETTE[0]);
        assert_eq!(authors.color(Some("Ada")), AUTHOR_PALETTE[1]);
    }

    #[test]
    fn missing_authors_take_the_first_ink_without_a_slot() {
        let authors = RevisionAuthors::default();
        for author in [None, Some(""), Some("  "), Some("Unknown")] {
            assert_eq!(authors.color(author), AUTHOR_PALETTE[0], "{author:?}");
        }
        assert_eq!(authors.color(Some("Ada")), AUTHOR_PALETTE[0]);
    }
}
