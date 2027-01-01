// @betteroffice/docx declaration utils/listState.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Pure list-state helpers that track whether the selection is in a
 * bullet or numbered list and at what indent level.
 * Re-export shim: implementations live in Rust behind the resident WASM
 * facade (`../wasm/pureListState`). Browser sync calls need
 * `preloadPureUtilsWasm()` first; Node/Bun need no preload.
 * @packageDocumentation
 * @public
 */
export { createDefaultListState, createBulletListState, createNumberedListState, isBulletListState, isNumberedListState, isAnyListState, getNextIndentLevel, getPreviousIndentLevel, toggleListType, } from '../wasm/pureListState';
export type { ListType, ListState } from '../wasm/pureListState';
