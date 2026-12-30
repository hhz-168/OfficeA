// @betteroffice/docx declaration utils/colorResolver.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Color Resolver - Convert OOXML colors to CSS.
 * Re-export shim: implementations live in Rust behind the resident WASM
 * facade (`../wasm/pureColor`). Browser sync calls need
 * `preloadPureUtilsWasm()` first; Node/Bun need no preload.
 */
export { blendColors, colorsEqual, createRgbColor, createThemeColor, darkenColor, ensureHexPrefix, generateThemeTintShadeMatrix, getContrastingColor, getThemeTintShadeHex, isBlack, isWhite, lightenColor, parseColorString, resolveColor, resolveColorToHex, resolveHighlightColor, resolveHighlightToCss, resolveShadingColor, } from '../wasm/pureColor';
export type { ThemeMatrixCell } from '../wasm/pureColor';
