/**
 * Color primitives and math shared across OOXML formats.
 * Re-export shim: implementations live in Rust behind the resident WASM
 * facade (`../wasm/pureColor`). Browser sync calls need
 * `preloadPureUtilsWasm()` first; Node/Bun need no preload.
 * @packageDocumentation
 * @public
 */
export {
  DEFAULT_THEME_COLORS,
  applyShade,
  applyTint,
  blendColors,
  darkenColor,
  generateThemeTintShadeMatrix,
  getContrastingColor,
  getThemeColorValue,
  getThemeTintShadeHex,
  hexToRgb,
  lightenColor,
  resolveColor,
  resolveColorToHex,
  resolveThemeColorSlot,
  rgbToHex,
} from '../wasm/pureColor';
export type { ThemeMatrixCell } from '../wasm/pureColor';
