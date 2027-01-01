// @betteroffice/docx declaration wasm/pureListState.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Resident WASM facade for the Rust list-state helpers
 * (`list_state.rs`, D7 follow-up). Results cross as flat `f64` so
 * `level`/`numId` keep exact JS values (`NaN`/`Infinity`/`-0`) and
 * `numId` key presence matches the TS originals. Browser sync calls
 * need `preloadPureUtilsWasm()` first (hard fail, no TS fallback);
 * Node/Bun disk-init via `ensure()`.
 */
export type ListType = 'bullet' | 'numbered' | 'none';
export interface ListState {
    type: ListType;
    level: number;
    isInList: boolean;
    numId?: number;
}
export declare function createDefaultListState(): ListState;
export declare function createBulletListState(level?: number, numId?: number): ListState;
export declare function createNumberedListState(level?: number, numId?: number): ListState;
export declare function isBulletListState(state: ListState | undefined): boolean;
export declare function isNumberedListState(state: ListState | undefined): boolean;
export declare function isAnyListState(state: ListState | undefined): boolean;
export declare function getNextIndentLevel(currentLevel: number): number;
export declare function getPreviousIndentLevel(currentLevel: number): number;
export declare function toggleListType(state: ListState | undefined, targetType: ListType): ListState;
