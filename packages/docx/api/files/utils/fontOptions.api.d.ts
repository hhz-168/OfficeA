// @betteroffice/docx declaration utils/fontOptions.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Shared FontOption shape + normaliser used by FontPicker components
 * in both adapters.
 * Re-export shim: implementations live in Rust behind the resident
 * WASM facade (`../wasm/pureFontOptions`). Browser sync calls need
 * `preloadPureUtilsWasm()` first; Node/Bun need no preload.
 * @packageDocumentation
 * @public
 */
export { normalizeFontFamilies, type FontOption } from '../wasm/pureFontOptions';
