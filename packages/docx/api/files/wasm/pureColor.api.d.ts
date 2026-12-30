// @betteroffice/docx declaration wasm/pureColor.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Resident WASM facade for the Rust color utils (`color.rs`, D7 follow-up).
 * Object arguments cross as JSON so absent vs empty-string fields keep
 * their distinction. Browser sync calls need `preloadPureUtilsWasm()`
 * first (hard fail, no TS fallback); Node/Bun disk-init via `ensure()`.
 */
import type { ColorValue, Theme, ThemeColorScheme, ThemeColorSlot } from '../types/drawingml';
/** Default theme colors (Office 2016). Constant: reading it never preloads. @public */
export declare const DEFAULT_THEME_COLORS: ThemeColorScheme;
/** @public */
export interface ThemeMatrixCell {
    hex: string;
    themeSlot: ThemeColorSlot;
    tint?: string;
    shade?: string;
    label: string;
}
/** @public */
export declare function hexToRgb(hex: string): {
    r: number;
    g: number;
    b: number;
};
/** @public */
export declare function rgbToHex(r: number, g: number, b: number): string;
/** @public */
export declare function applyTint(hex: string, tint: number): string;
/** @public */
export declare function applyShade(hex: string, shade: number): string;
/** @public */
export declare function getThemeColorValue(theme: Theme | null | undefined, slot: ThemeColorSlot): string;
/** @public */
export declare function resolveThemeColorSlot(colorName: string): ThemeColorSlot | null;
/** @public */
export declare function resolveColor(color: ColorValue | undefined | null, theme: Theme | null | undefined, defaultColor?: string): string;
/** @public */
export declare function resolveColorToHex(color: ColorValue | undefined | null, theme: Theme | null | undefined): string | undefined;
/** @public */
export declare function getContrastingColor(backgroundColor: ColorValue | undefined | null, theme: Theme | null | undefined): string;
/** @public */
export declare function darkenColor(color: ColorValue | undefined | null, theme: Theme | null | undefined, percent: number): string;
/** @public */
export declare function lightenColor(color: ColorValue | undefined | null, theme: Theme | null | undefined, percent: number): string;
/** @public */
export declare function blendColors(color1: ColorValue | undefined | null, color2: ColorValue | undefined | null, ratio: number, theme: Theme | null | undefined): string;
/** @public */
export declare function getThemeTintShadeHex(baseHex: string, type: 'tint' | 'shade', fraction: number): string;
/** @public */
export declare function generateThemeTintShadeMatrix(colorScheme?: ThemeColorScheme | null): ThemeMatrixCell[][];
export declare function resolveHighlightColor(highlight: string | undefined): string;
export declare function resolveShadingColor(color: ColorValue | undefined | null, theme: Theme | null | undefined): string;
export declare function isBlack(color: ColorValue | undefined | null, theme: Theme | null | undefined): boolean;
export declare function isWhite(color: ColorValue | undefined | null, theme: Theme | null | undefined): boolean;
export declare function parseColorString(colorString: string | undefined): ColorValue | undefined;
export declare function createThemeColor(themeColor: ThemeColorSlot, tint?: number, shade?: number): ColorValue;
export declare function createRgbColor(hex: string): ColorValue;
export declare function ensureHexPrefix(hex: string): string;
export declare function resolveHighlightToCss(value: string): string;
export declare function colorsEqual(color1: ColorValue | undefined | null, color2: ColorValue | undefined | null, theme: Theme | null | undefined): boolean;
