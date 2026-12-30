import { beforeAll, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import {
  DEFAULT_THEME_COLORS,
  applyShade,
  applyTint,
  blendColors,
  colorsEqual,
  createRgbColor,
  createThemeColor,
  darkenColor,
  ensureHexPrefix,
  generateThemeTintShadeMatrix,
  getContrastingColor,
  getThemeColorValue,
  getThemeTintShadeHex,
  hexToRgb,
  isBlack,
  isWhite,
  lightenColor,
  parseColorString,
  resolveColor,
  resolveColorToHex,
  resolveHighlightColor,
  resolveHighlightToCss,
  resolveShadingColor,
  resolveThemeColorSlot,
  rgbToHex,
} from './pureColor';
import { mergeFontFamily } from './pureFontFamily';
import { preloadPureUtilsWasm } from './pureUtils';
import { engineKind } from './engineParse';

// Boundary parity: the frozen golden (generated from the deleted TS
// originals) replayed through the real wasm boundary. Run with
// `bun test --isolate` like the other wasm routing tests.
type Case = unknown[];
const golden = JSON.parse(
  readFileSync(
    resolve(import.meta.dir, '../../../../crates/docx-parse/tests/fixtures/color-font-golden.json'),
    'utf8'
  )
) as Record<string, Case[]>;

const view = new DataView(new ArrayBuffer(8));
function fromBits(hex: string): number {
  view.setBigUint64(0, BigInt(`0x${hex}`));
  return view.getFloat64(0);
}

const customTheme = {
  colorScheme: {
    dk1: '010203',
    lt1: 'FEFEFE',
    dk2: '101010',
    lt2: '202020',
    accent1: 'FF0000',
    accent2: '00FF00',
    accent3: '0000FF',
    accent4: 'FFFF00',
    accent5: 'FF00FF',
    accent6: '00FFFF',
    hlink: '123456',
    folHlink: '654321',
  },
};

beforeAll(async () => {
  if (engineKind !== 'native') {
    await preloadPureUtilsWasm(
      new Uint8Array(readFileSync(resolve(import.meta.dir, 'generated/parse/docx_parse_bg.wasm')))
    );
  }
});

test('DEFAULT_THEME_COLORS stays readable as a TS constant', () => {
  expect(DEFAULT_THEME_COLORS.accent1).toBe('4472C4');
  expect(DEFAULT_THEME_COLORS.folHlink).toBe('954F72');
});

test('color primitives match the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const [input, expected] of golden.hexToRgb as [string, string[]][]) {
    const rgb = hexToRgb(input);
    [rgb.r, rgb.g, rgb.b].forEach((actual, i) => {
      expect(Object.is(actual, fromBits(expected[i]))).toBe(true);
    });
    checked++;
  }
  for (const [args, expected] of golden.rgbToHex as [string[], string][]) {
    expect(rgbToHex(...(args.map(fromBits) as [number, number, number]))).toBe(expected);
    checked++;
  }
  for (const [key, fn] of [
    ['applyTint', applyTint],
    ['applyShade', applyShade],
  ] as const) {
    for (const [hex, value, expected] of golden[key] as [string, string, string][]) {
      expect(fn(hex, fromBits(value))).toBe(expected);
      checked++;
    }
  }
  for (const [hex, kind, value, expected] of golden.tintShadeHex as [
    string,
    'tint' | 'shade',
    string,
    string,
  ][]) {
    expect(getThemeTintShadeHex(hex, kind, fromBits(value))).toBe(expected);
    checked++;
  }
  for (const [input, expected] of golden.slot as [string, string | null][]) {
    expect(resolveThemeColorSlot(input) as string | null).toBe(expected);
    checked++;
  }
  for (const [theme, slot, expected] of golden.themeValue as [never, never, string][]) {
    expect(getThemeColorValue(theme, slot)).toBe(expected);
    checked++;
  }
  expect(checked).toBeGreaterThan(9000);
});

test('color resolution matches the frozen golden', () => {
  let checked = 0;
  for (const c of golden.resolveCases) {
    const [color, theme] = c as [never, never];
    expect(resolveColor(color, theme)).toBe(c[2] as string);
    expect(resolveColorToHex(color, theme) ?? null).toBe(c[3] as string | null);
    expect(resolveShadingColor(color, theme)).toBe(c[4] as string);
    expect(isBlack(color, theme)).toBe(c[5] as boolean);
    expect(isWhite(color, theme)).toBe(c[6] as boolean);
    expect(getContrastingColor(color, theme)).toBe(c[7] as string);
    checked++;
  }
  for (const [color, percent, dark, light] of golden.darkenLighten as [
    never,
    string,
    string,
    string,
  ][]) {
    expect(darkenColor(color, customTheme, fromBits(percent))).toBe(dark);
    expect(lightenColor(color, customTheme, fromBits(percent))).toBe(light);
    checked++;
  }
  for (const [color1, color2, ratio, expected] of golden.blend as [
    never,
    never,
    string,
    string,
  ][]) {
    expect(blendColors(color1, color2, fromBits(ratio), customTheme)).toBe(expected);
    checked++;
  }
  for (const [color1, color2, theme, expected] of golden.colorsEqual as [
    never,
    never,
    never,
    boolean,
  ][]) {
    expect(colorsEqual(color1, color2, theme)).toBe(expected);
    checked++;
  }
  expect(checked).toBeGreaterThan(900);
});

test('color construction matches the frozen golden', () => {
  let checked = 0;
  for (const [input, expected] of golden.highlight as [string | null, string][]) {
    expect(resolveHighlightColor(input ?? undefined)).toBe(expected);
    checked++;
  }
  for (const [input, expected] of golden.highlightToCss as [string, string][]) {
    expect(resolveHighlightToCss(input)).toBe(expected);
    checked++;
  }
  for (const [input, expected] of golden.ensureHex as [string, string][]) {
    expect(ensureHexPrefix(input)).toBe(expected);
    checked++;
  }
  for (const [input, expected] of golden.parseColor as [string | null, unknown][]) {
    expect(parseColorString(input ?? undefined) ?? null).toEqual(expected as never);
    checked++;
  }
  for (const [slot, tint, shade, expected] of golden.createTheme as [
    never,
    string | null,
    string | null,
    unknown,
  ][]) {
    expect(
      createThemeColor(
        slot,
        tint === null ? undefined : fromBits(tint),
        shade === null ? undefined : fromBits(shade)
      )
    ).toEqual(expected);
    checked++;
  }
  for (const [input, expected] of golden.createRgb as [string, unknown][]) {
    expect(createRgbColor(input)).toEqual(expected);
    checked++;
  }
  for (const [scheme, expected] of golden.matrix as [never, unknown][]) {
    expect(generateThemeTintShadeMatrix(scheme)).toEqual(expected);
    checked++;
  }
  expect(checked).toBeGreaterThan(150);
});

test('mergeFontFamily matches the frozen golden', () => {
  let checked = 0;
  for (const [target, source, expected] of golden.mergeFont as [never, never, unknown][]) {
    expect(mergeFontFamily(target ?? undefined, source)).toEqual(expected);
    checked++;
  }
  expect(checked).toBe(110);
});
