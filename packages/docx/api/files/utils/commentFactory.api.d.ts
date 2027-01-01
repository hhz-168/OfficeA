// @betteroffice/docx declaration utils/commentFactory.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Comment thread entry factory.
 * Re-export shim: implementations live in Rust behind the resident WASM
 * facade (`../wasm/pureComment`). Browser sync calls need
 * `preloadPureUtilsWasm()` first; Node/Bun need no preload.
 */
export { createComment } from '../wasm/pureComment';
