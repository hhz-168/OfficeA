//! Port of `packages/docx/src/utils/commentIdAllocator.ts` and
//! `commentFactory.ts`. Ids stay `f64` to keep JS number semantics; the
//! factory takes epoch milliseconds instead of reading the clock, matching
//! `new Date(ms).toISOString()`.

pub const PENDING_COMMENT_ID: f64 = -1.0;

#[derive(Debug, Clone)]
pub struct CommentIdAllocator {
    next_id: f64,
}

impl Default for CommentIdAllocator {
    fn default() -> Self {
        Self::new()
    }
}

impl CommentIdAllocator {
    pub fn new() -> Self {
        Self { next_id: 1.0 }
    }

    pub fn next_id(&mut self) -> f64 {
        let id = self.next_id;
        self.next_id += 1.0;
        id
    }

    pub fn seed_above(&mut self, max_id: f64) {
        if max_id >= self.next_id {
            self.next_id = max_id + 1.0;
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CreatedComment {
    pub id: f64,
    pub author: String,
    pub date: String,
    pub text: String,
    pub parent_id: Option<f64>,
}

impl CreatedComment {
    /// The `Comment` object shape the TS factory returns.
    pub fn to_json(&self) -> serde_json::Value {
        let mut comment = serde_json::json!({
            "id": self.id,
            "author": self.author,
            "date": self.date,
            "content": [{
                "type": "paragraph",
                "formatting": {},
                "content": [{
                    "type": "run",
                    "formatting": {},
                    "content": [{ "type": "text", "text": self.text }],
                }],
            }],
        });
        if let Some(parent_id) = self.parent_id {
            comment["parentId"] = serde_json::json!(parent_id);
        }
        comment
    }
}

/// `None` when JS `new Date(epoch_ms).toISOString()` would throw `RangeError`.
pub fn create_comment(
    allocator: &mut CommentIdAllocator,
    text: &str,
    author_name: &str,
    parent_id: Option<f64>,
    epoch_ms: f64,
) -> Option<CreatedComment> {
    let date = iso_string_from_epoch_ms(epoch_ms)?;
    Some(CreatedComment {
        id: allocator.next_id(),
        author: author_name.to_owned(),
        date,
        text: text.to_owned(),
        parent_id,
    })
}

/// ECMA-262 `Date.prototype.toISOString` for a millisecond time value.
pub fn iso_string_from_epoch_ms(epoch_ms: f64) -> Option<String> {
    if !epoch_ms.is_finite() || epoch_ms.abs() > 8.64e15 {
        return None;
    }
    let ms = epoch_ms.trunc() as i64;
    let days = ms.div_euclid(86_400_000);
    let day_ms = ms.rem_euclid(86_400_000);
    let (hour, minute, second, milli) = (
        day_ms / 3_600_000,
        day_ms / 60_000 % 60,
        day_ms / 1_000 % 60,
        day_ms % 1_000,
    );
    let (year, month, day) = civil_from_days(days);
    let year = if (0..=9999).contains(&year) {
        format!("{year:04}")
    } else if year > 9999 {
        format!("+{year:06}")
    } else {
        format!("-{:06}", -year)
    };
    Some(format!(
        "{year}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{milli:03}Z"
    ))
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { y + 1 } else { y }, month, day)
}

// ---------------------------------------------------------------------------
// Resident facade boundary (stage 2-3 D7 follow-up). The allocator state
// (`next_id`) stays in the TS facade object so creating an allocator never
// forces a preload; each operation crosses statelessly as f64, preserving
// NaN/Infinity/-0 exactly. `create_comment` takes the already-allocated id
// (the facade calls `allocator.next()` first, as the TS original did) plus
// epoch milliseconds; id/parentId return as f64 bit patterns so non-finite
// values survive JSON. Lone surrogates in text/author cross as U+FFFD.
// Plain functions serve the native bindings; `pure_*` are the wasm exports.
// ---------------------------------------------------------------------------

pub fn comment_allocator_next(next_id: f64) -> Vec<f64> {
    let mut allocator = CommentIdAllocator { next_id };
    let id = allocator.next_id();
    vec![id, allocator.next_id]
}

pub fn comment_allocator_seed_above(next_id: f64, max_id: f64) -> f64 {
    let mut allocator = CommentIdAllocator { next_id };
    allocator.seed_above(max_id);
    allocator.next_id
}

/// `None` when JS `new Date(epoch_ms).toISOString()` would throw `RangeError`;
/// the facade rethrows it as such.
pub fn comment_create_json(
    id: f64,
    text: &str,
    author_name: &str,
    has_parent: bool,
    parent_id: f64,
    epoch_ms: f64,
) -> Option<String> {
    let mut allocator = CommentIdAllocator { next_id: id };
    let comment = create_comment(
        &mut allocator,
        text,
        author_name,
        has_parent.then_some(parent_id),
        epoch_ms,
    )?;
    Some(
        serde_json::json!({
            "id": format!("{:016x}", comment.id.to_bits()),
            "author": comment.author,
            "date": comment.date,
            "content": comment.to_json()["content"].clone(),
            "hasParent": comment.parent_id.is_some(),
            "parentId": comment.parent_id.map(|parent| format!("{:016x}", parent.to_bits())),
        })
        .to_string(),
    )
}

#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_comment_allocator_next(next_id: f64) -> Vec<f64> {
    comment_allocator_next(next_id)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_comment_allocator_seed_above(next_id: f64, max_id: f64) -> f64 {
    comment_allocator_seed_above(next_id, max_id)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_create_comment_json(
    id: f64,
    text: &str,
    author_name: &str,
    has_parent: bool,
    parent_id: f64,
    epoch_ms: f64,
) -> Option<String> {
    comment_create_json(id, text, author_name, has_parent, parent_id, epoch_ms)
}
