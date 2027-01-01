// @betteroffice/docx declaration utils/fontDeobfuscation.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Embedded font de-obfuscation (ECMA-376 Part 4 §2.8.1).
 * Re-export shim: implementations live in Rust behind the resident WASM
 * facade (`../wasm/pureFontDeobfuscation`). Browser sync calls need
 * `preloadPureUtilsWasm()` first; Node/Bun need no preload.
 */
export { deobfuscateFont, isValidFontKey } from '../wasm/pureFontDeobfuscation';
