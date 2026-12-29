//! Rust port of `packages/docx/src/utils/listState.ts` — pure helpers
//! tracking whether the selection is in a bullet or numbered list and
//! at what indent level. `level`/`num_id` keep JS `f64` semantics
//! (`Math.min`/`Math.max` propagate `NaN`); `num_id: None` models an
//! absent/`undefined` `numId`. TS call sites stay until a resident
//! WASM facade can serve them synchronously; parity is pinned by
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
