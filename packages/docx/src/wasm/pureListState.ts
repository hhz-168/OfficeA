/**
 * Resident WASM facade for the Rust list-state helpers
 * (`list_state.rs`, D7 follow-up). Results cross as flat `f64` so
 * `level`/`numId` keep exact JS values (`NaN`/`Infinity`/`-0`) and
 * `numId` key presence matches the TS originals. Browser sync calls
 * need `preloadPureUtilsWasm()` first (hard fail, no TS fallback);
 * Node/Bun disk-init via `ensure()`.
 */

import { pureUtilsGlue } from './pureUtils';

export type ListType = 'bullet' | 'numbered' | 'none';

export interface ListState {
  type: ListType;
  level: number;
  isInList: boolean;
  numId?: number;
}

type ListStateExports = {
  pure_create_default_list_state(): ArrayLike<number>;
  pure_create_bullet_list_state(level: number, numId: number | undefined): ArrayLike<number>;
  pure_create_numbered_list_state(level: number, numId: number | undefined): ArrayLike<number>;
  pure_is_bullet_list_state(stateType: string | undefined): boolean;
  pure_is_numbered_list_state(stateType: string | undefined): boolean;
  pure_is_any_list_state(isInListStrict: boolean): boolean;
  pure_get_next_indent_level(currentLevel: number): number;
  pure_get_previous_indent_level(currentLevel: number): number;
  pure_toggle_list_type(
    stateType: string | undefined,
    stateLevel: number,
    stateIsInListTruthy: boolean,
    targetType: string | undefined
  ): ArrayLike<number>;
};

let capabilityChecked = false;

function listStateGlue(): ListStateExports {
  const glue = pureUtilsGlue() as unknown as ListStateExports;
  if (!capabilityChecked) {
    if (typeof glue.pure_toggle_list_type !== 'function') {
      throw new Error(
        'List state wasm exports are missing (pure_toggle_list_type); the wasm ' +
          'asset and JS glue appear to come from different versions — align the package ' +
          'version or refresh the asset cache'
      );
    }
    capabilityChecked = true;
  }
  return glue;
}

const LIST_TYPES: ListType[] = ['none', 'bullet', 'numbered'];

function decodeListState(flat: ArrayLike<number>): ListState {
  const state: ListState = {
    type: LIST_TYPES[flat[0]],
    level: flat[1],
    isInList: flat[2] === 1,
  };
  if (flat[3] === 1) {
    state.numId = flat[4] === 1 ? flat[5] : undefined;
  }
  return state;
}

export function createDefaultListState(): ListState {
  return decodeListState(listStateGlue().pure_create_default_list_state());
}

export function createBulletListState(level = 0, numId?: number): ListState {
  return decodeListState(listStateGlue().pure_create_bullet_list_state(level, numId));
}

export function createNumberedListState(level = 0, numId?: number): ListState {
  return decodeListState(listStateGlue().pure_create_numbered_list_state(level, numId));
}

export function isBulletListState(state: ListState | undefined): boolean {
  return listStateGlue().pure_is_bullet_list_state(state?.type);
}

export function isNumberedListState(state: ListState | undefined): boolean {
  return listStateGlue().pure_is_numbered_list_state(state?.type);
}

export function isAnyListState(state: ListState | undefined): boolean {
  return listStateGlue().pure_is_any_list_state(state?.isInList === true);
}

export function getNextIndentLevel(currentLevel: number): number {
  return listStateGlue().pure_get_next_indent_level(currentLevel);
}

export function getPreviousIndentLevel(currentLevel: number): number {
  return listStateGlue().pure_get_previous_indent_level(currentLevel);
}

export function toggleListType(state: ListState | undefined, targetType: ListType): ListState {
  return decodeListState(
    listStateGlue().pure_toggle_list_type(
      state?.type,
      state ? state.level : 0,
      state?.isInList ? true : false,
      targetType
    )
  );
}
