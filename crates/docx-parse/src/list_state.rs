//! Rust port of `packages/docx/src/utils/listState.ts` — pure helpers
//! tracking whether the selection is in a bullet or numbered list and
//! at what indent level. `level`/`num_id` keep JS `f64` semantics
//! (`Math.min`/`Math.max` propagate `NaN`); `num_id: None` models an
//! absent/`undefined` `numId`. Served to TS through the resident WASM
//! facade (`pureListState.ts`, D7 follow-up); parity is pinned by
//! `tests/table_list_formatting_parity.rs`.

use crate::pure_utils::{js_max, js_min};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListType {
    Bullet,
    Numbered,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListState {
    pub list_type: ListType,
    pub level: f64,
    pub is_in_list: bool,
    pub num_id: Option<f64>,
}

pub fn create_default_list_state() -> ListState {
    ListState {
        list_type: ListType::None,
        level: 0.0,
        is_in_list: false,
        num_id: None,
    }
}

pub fn create_bullet_list_state(level: f64, num_id: Option<f64>) -> ListState {
    ListState {
        list_type: ListType::Bullet,
        level,
        is_in_list: true,
        num_id,
    }
}

pub fn create_numbered_list_state(level: f64, num_id: Option<f64>) -> ListState {
    ListState {
        list_type: ListType::Numbered,
        level,
        is_in_list: true,
        num_id,
    }
}

pub fn is_bullet_list_state(state: Option<&ListState>) -> bool {
    matches!(state, Some(s) if s.list_type == ListType::Bullet)
}

pub fn is_numbered_list_state(state: Option<&ListState>) -> bool {
    matches!(state, Some(s) if s.list_type == ListType::Numbered)
}

pub fn is_any_list_state(state: Option<&ListState>) -> bool {
    matches!(state, Some(s) if s.is_in_list)
}

pub fn get_next_indent_level(current_level: f64) -> f64 {
    js_min(current_level + 1.0, 8.0)
}

pub fn get_previous_indent_level(current_level: f64) -> f64 {
    js_max(current_level - 1.0, 0.0)
}

pub fn toggle_list_type(state: Option<&ListState>, target_type: ListType) -> ListState {
    if matches!(state, Some(s) if s.list_type == target_type) {
        return create_default_list_state();
    }
    let level = match state {
        Some(s) if s.is_in_list => s.level,
        _ => 0.0,
    };
    match target_type {
        ListType::Bullet => create_bullet_list_state(level, None),
        ListType::Numbered => create_numbered_list_state(level, None),
        ListType::None => create_default_list_state(),
    }
}

// ---------------------------------------------------------------------------
// Resident facade boundary (stage 2-3 D7 follow-up): a `ListState`
// result crosses as flat `f64` — [type code (0 none, 1 bullet,
// 2 numbered), level, is_in_list 0/1, num_id key present 0/1, num_id
// value present 0/1, num_id] — so `level`/`num_id` keep exact JS
// values (`NaN`/`Infinity`/`-0`) and the facade can rebuild the object
// with the original key presence (`createBulletListState` always sets
// the `numId` key, possibly `undefined`; the default state omits it).
// State arguments cross decomposed: the `type` string verbatim (so
// out-of-type strings still compare unequal to every `ListType`, and
// `toggle` equality matches JS `===` on strings), `level` as `f64`,
// and `isInList` pre-reduced by the facade to the exact predicate each
// function applies (`=== true` for `isAnyListState`, truthiness for
// `toggleListType`). A lone surrogate in a `type` string crosses as
// U+FFFD, which can only matter for out-of-type strings. Plain
// `list_state_*` functions serve the native bindings; `pure_*` wasm
// wrappers follow the D7 naming.
// ---------------------------------------------------------------------------

fn list_type_code(list_type: ListType) -> f64 {
    match list_type {
        ListType::None => 0.0,
        ListType::Bullet => 1.0,
        ListType::Numbered => 2.0,
    }
}

fn list_state_flat(state: ListState, num_id_key_present: bool) -> Vec<f64> {
    vec![
        list_type_code(state.list_type),
        state.level,
        if state.is_in_list { 1.0 } else { 0.0 },
        if num_id_key_present { 1.0 } else { 0.0 },
        if state.num_id.is_some() { 1.0 } else { 0.0 },
        state.num_id.unwrap_or(0.0),
    ]
}

pub fn list_state_create_default_flat() -> Vec<f64> {
    list_state_flat(create_default_list_state(), false)
}

pub fn list_state_create_bullet_flat(level: f64, num_id: Option<f64>) -> Vec<f64> {
    list_state_flat(create_bullet_list_state(level, num_id), true)
}

pub fn list_state_create_numbered_flat(level: f64, num_id: Option<f64>) -> Vec<f64> {
    list_state_flat(create_numbered_list_state(level, num_id), true)
}

pub fn list_state_is_bullet(state_type: Option<&str>) -> bool {
    state_type == Some("bullet")
}

pub fn list_state_is_numbered(state_type: Option<&str>) -> bool {
    state_type == Some("numbered")
}

pub fn list_state_is_any(is_in_list_strict: bool) -> bool {
    is_in_list_strict
}

pub fn list_state_toggle_flat(
    state_type: Option<&str>,
    state_level: f64,
    state_is_in_list_truthy: bool,
    target_type: Option<&str>,
) -> Vec<f64> {
    if state_type == target_type {
        return list_state_create_default_flat();
    }
    let level = if state_is_in_list_truthy {
        state_level
    } else {
        0.0
    };
    match target_type {
        Some("bullet") => list_state_create_bullet_flat(level, None),
        Some("numbered") => list_state_create_numbered_flat(level, None),
        _ => list_state_create_default_flat(),
    }
}

#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_create_default_list_state() -> Vec<f64> {
    list_state_create_default_flat()
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_create_bullet_list_state(level: f64, num_id: Option<f64>) -> Vec<f64> {
    list_state_create_bullet_flat(level, num_id)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_create_numbered_list_state(level: f64, num_id: Option<f64>) -> Vec<f64> {
    list_state_create_numbered_flat(level, num_id)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_is_bullet_list_state(state_type: Option<String>) -> bool {
    list_state_is_bullet(state_type.as_deref())
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_is_numbered_list_state(state_type: Option<String>) -> bool {
    list_state_is_numbered(state_type.as_deref())
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_is_any_list_state(is_in_list_strict: bool) -> bool {
    list_state_is_any(is_in_list_strict)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_get_next_indent_level(current_level: f64) -> f64 {
    get_next_indent_level(current_level)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_get_previous_indent_level(current_level: f64) -> f64 {
    get_previous_indent_level(current_level)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_toggle_list_type(
    state_type: Option<String>,
    state_level: f64,
    state_is_in_list_truthy: bool,
    target_type: Option<String>,
) -> Vec<f64> {
    list_state_toggle_flat(
        state_type.as_deref(),
        state_level,
        state_is_in_list_truthy,
        target_type.as_deref(),
    )
}
