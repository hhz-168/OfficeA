/**
 * Resident WASM facade for the Rust color utils (`color.rs`, D7 follow-up).
 * Object arguments cross as JSON so absent vs empty-string fields keep
 * their distinction. Browser sync calls need `preloadPureUtilsWasm()`
 * first (hard fail, no TS fallback); Node/Bun disk-init via `ensure()`.
 */

import { pureUtilsGlue } from './pureUtils';
import type {
  ColorValue,
  Theme,
  ThemeColorScheme,
  ThemeColorSlot,
} from '../types/drawingml';

type ColorExports = {
  pure_hex_to_rgb(hex: string): Float64Array;
  pure_rgb_to_hex(r: number, g: number, b: number): string;
  pure_apply_tint(hex: string, tint: number): string;
  pure_apply_shade(hex: string, shade: number): string;
  pure_get_theme_color_value(themeJson: string, slot: string): string;
  pure_resolve_theme_color_slot(colorName: string): string | undefined;
  pure_resolve_color(colorJson: string, themeJson: string, defaultColor: string): string;
  pure_resolve_color_to_hex(colorJson: string, themeJson: string): string | undefined;
  pure_get_contrasting_color(colorJson: string, themeJson: string): string;
  pure_darken_color(colorJson: string, themeJson: string, percent: number): string;
  pure_lighten_color(colorJson: string, themeJson: string, percent: number): string;
  pure_blend_colors(
    color1Json: string,
    color2Json: string,
    ratio: number,
    themeJson: string
  ): string;
  pure_get_theme_tint_shade_hex(baseHex: string, kind: string, fraction: number): string;
  pure_generate_theme_tint_shade_matrix(schemeJson: string): string;
  pure_resolve_highlight_color(highlight: string | undefined): string;
  pure_resolve_shading_color(colorJson: string, themeJson: string): string;
  pure_is_black(colorJson: string, themeJson: string): boolean;
  pure_is_white(colorJson: string, themeJson: string): boolean;
  pure_parse_color_string(colorString: string | undefined): string | undefined;
  pure_create_theme_color(
    themeColor: string,
    tint: number | undefined,
    shade: number | undefined
  ): string;
  pure_create_rgb_color(hex: string): string;
  pure_ensure_hex_prefix(hex: string): string;
  pure_resolve_highlight_to_css(value: string): string;
  pure_colors_equal(color1Json: string, color2Json: string, themeJson: string): boolean;
};

let capabilityChecked = false;

function colorGlue(): ColorExports {
  const glue = pureUtilsGlue() as unknown as ColorExports;
  if (!capabilityChecked) {
    if (typeof glue.pure_resolve_color !== 'function') {
      throw new Error(
        'Color utils wasm exports are missing (pure_resolve_color); the wasm asset and JS glue ' +
          'appear to come from different versions — align the package version or refresh the asset cache'
      );
    }
    capabilityChecked = true;
  }
  return glue;
}

const json = (value: unknown): string => JSON.stringify(value ?? null);

/** Default theme colors (Office 2016). Constant: reading it never preloads. @public */
export const DEFAULT_THEME_COLORS: ThemeColorScheme = {
  dk1: '000000',
  lt1: 'FFFFFF',
  dk2: '44546A',
  lt2: 'E7E6E6',
  accent1: '4472C4',
  accent2: 'ED7D31',
  accent3: 'A5A5A5',
  accent4: 'FFC000',
  accent5: '5B9BD5',
  accent6: '70AD47',
  hlink: '0563C1',
  folHlink: '954F72',
};

/** @public */
export interface ThemeMatrixCell {
  hex: string;
  themeSlot: ThemeColorSlot;
  tint?: string;
  shade?: string;
  label: string;
}

/** @public */
export function hexToRgb(hex: string): { r: number; g: number; b: number } {
  const [r, g, b] = colorGlue().pure_hex_to_rgb(hex);
  return { r, g, b };
}

/** @public */
export function rgbToHex(r: number, g: number, b: number): string {
  return colorGlue().pure_rgb_to_hex(r, g, b);
}

/** @public */
export function applyTint(hex: string, tint: number): string {
  return colorGlue().pure_apply_tint(hex, tint);
}

/** @public */
export function applyShade(hex: string, shade: number): string {
  return colorGlue().pure_apply_shade(hex, shade);
}

/** @public */
export function getThemeColorValue(theme: Theme | null | undefined, slot: ThemeColorSlot): string {
  return colorGlue().pure_get_theme_color_value(json(theme), slot);
}

/** @public */
export function resolveThemeColorSlot(colorName: string): ThemeColorSlot | null {
  return (colorGlue().pure_resolve_theme_color_slot(colorName) as ThemeColorSlot) ?? null;
}

/** @public */
export function resolveColor(
  color: ColorValue | undefined | null,
  theme: Theme | null | undefined,
  defaultColor: string = '000000'
): string {
  return colorGlue().pure_resolve_color(json(color), json(theme), defaultColor);
}

/** @public */
export function resolveColorToHex(
  color: ColorValue | undefined | null,
  theme: Theme | null | undefined
): string | undefined {
  return colorGlue().pure_resolve_color_to_hex(json(color), json(theme)) ?? undefined;
}

/** @public */
export function getContrastingColor(
  backgroundColor: ColorValue | undefined | null,
  theme: Theme | null | undefined
): string {
  return colorGlue().pure_get_contrasting_color(json(backgroundColor), json(theme));
}

/** @public */
export function darkenColor(
  color: ColorValue | undefined | null,
  theme: Theme | null | undefined,
  percent: number
): string {
  return colorGlue().pure_darken_color(json(color), json(theme), percent);
}

/** @public */
export function lightenColor(
  color: ColorValue | undefined | null,
  theme: Theme | null | undefined,
  percent: number
): string {
  return colorGlue().pure_lighten_color(json(color), json(theme), percent);
}

/** @public */
export function blendColors(
  color1: ColorValue | undefined | null,
  color2: ColorValue | undefined | null,
  ratio: number,
  theme: Theme | null | undefined
): string {
  return colorGlue().pure_blend_colors(json(color1), json(color2), ratio, json(theme));
}

/** @public */
export function getThemeTintShadeHex(
  baseHex: string,
  type: 'tint' | 'shade',
  fraction: number
): string {
  return colorGlue().pure_get_theme_tint_shade_hex(baseHex, type, fraction);
}

/** @public */
export function generateThemeTintShadeMatrix(
  colorScheme?: ThemeColorScheme | null
): ThemeMatrixCell[][] {
  return JSON.parse(
    colorGlue().pure_generate_theme_tint_shade_matrix(json(colorScheme))
  ) as ThemeMatrixCell[][];
}

export function resolveHighlightColor(highlight: string | undefined): string {
  return colorGlue().pure_resolve_highlight_color(highlight);
}

export function resolveShadingColor(
  color: ColorValue | undefined | null,
  theme: Theme | null | undefined
): string {
  return colorGlue().pure_resolve_shading_color(json(color), json(theme));
}

export function isBlack(
  color: ColorValue | undefined | null,
  theme: Theme | null | undefined
): boolean {
  return colorGlue().pure_is_black(json(color), json(theme));
}

export function isWhite(
  color: ColorValue | undefined | null,
  theme: Theme | null | undefined
): boolean {
  return colorGlue().pure_is_white(json(color), json(theme));
}

export function parseColorString(colorString: string | undefined): ColorValue | undefined {
  const result = colorGlue().pure_parse_color_string(colorString) ?? undefined;
  return result === undefined ? undefined : (JSON.parse(result) as ColorValue);
}

export function createThemeColor(
  themeColor: ThemeColorSlot,
  tint?: number,
  shade?: number
): ColorValue {
  return JSON.parse(colorGlue().pure_create_theme_color(themeColor, tint, shade)) as ColorValue;
}

export function createRgbColor(hex: string): ColorValue {
  return JSON.parse(colorGlue().pure_create_rgb_color(hex)) as ColorValue;
}

export function ensureHexPrefix(hex: string): string {
  return colorGlue().pure_ensure_hex_prefix(hex);
}

export function resolveHighlightToCss(value: string): string {
  return colorGlue().pure_resolve_highlight_to_css(value);
}

export function colorsEqual(
  color1: ColorValue | undefined | null,
  color2: ColorValue | undefined | null,
  theme: Theme | null | undefined
): boolean {
  return colorGlue().pure_colors_equal(json(color1), json(color2), json(theme));
}
