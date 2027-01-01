// @betteroffice/docx declaration utils/tableSplitAlgorithm.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Shared table split algorithm — model-agnostic core logic.
 * Re-export shim: implementations live in Rust behind the resident WASM
 * facade (`../wasm/pureTableSplit`). Browser sync calls need
 * `preloadPureUtilsWasm()` first; Node/Bun need no preload.
 */
export { sumColumnWidths, redistributeColumnWidths, computeSplitLayout, buildAnchorMaps, computeSplitDialogDefaults, } from '../wasm/pureTableSplit';
export type { CellAnchor, SplitTarget, SplitLayoutResult } from '../wasm/pureTableSplit';
