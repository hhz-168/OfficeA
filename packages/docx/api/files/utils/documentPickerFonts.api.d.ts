// @betteroffice/docx declaration utils/documentPickerFonts.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Discover the fonts a document actually references and that the
 * browser can render, so they can be offered in the font picker under
 * a "Document fonts" group.
 * Re-export shim: implementations live in Rust behind the resident
 * WASM facade (`../wasm/pureFontPicker`). Browser sync calls need
 * `preloadPureUtilsWasm()` first; Node/Bun need no preload.
 * @packageDocumentation
 * @public
 */
export { selectRenderableFonts, getRenderableDocumentFonts, excludeFontsByName, type RenderableFontOptions, } from '../wasm/pureFontPicker';
