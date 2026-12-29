// Regenerates color-font-golden.json from the TS originals:
//   bun crates/docx-parse/tests/fixtures/generate-color-font-golden.ts
// Numbers that may be NaN/Infinity/-0 are f64 bit patterns (hex).
import * as color from '../../../../packages/docx/src/utils/colorResolver';
import * as dml from '../../../../packages/docx/src/utils/drawingmlColor';
import { mergeFontFamily } from '../../../../packages/docx/src/utils/fontFamilyMerge';

const view = new DataView(new ArrayBuffer(8));
const bits = (n: number) => {
  view.setFloat64(0, n);
  return view.getBigUint64(0).toString(16).padStart(16, '0');
};

let state = 0x2_4;
const rand = () => {
  state = (state + 0x6d2b79f5) | 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const pick = <T,>(xs: T[]) => xs[Math.floor(rand() * xs.length)];

const hexCases = [
  '', '0', 'FF0000', 'ff0000', 'Ff00Aa', 'FFF', '12345', '1234567', '#FF0000',
  'GGGGGG', '1G2H3I', '  FF00', '+F0000', '-10000', '0xFF00', 'ZZ', 'abcdef',
  'ABCDEF', '000000', 'FFFFFF', '808080', '１２３４５６', 'ééé', '😀😀',
  'f', 'ff', 'fff', 'ffff', 'fffff', ' 1 2 3', '\tFF0000', 'FF 000',
];
const hexAlphabet = '0123456789abcdefABCDEFxyz #+-';
for (let i = 0; i < 120; i++) {
  let s = '';
  const len = Math.floor(rand() * 10);
  for (let j = 0; j < len; j++) s += hexAlphabet[Math.floor(rand() * hexAlphabet.length)];
  hexCases.push(s);
}
const factors = [
  0, -0, 1, -1, 0.5, 0.25, 0.75, 0.8, 0.6, 0.4, 0.99, 0.01, 1.5, -0.5,
  NaN, Infinity, -Infinity, 1 / 3, 128 / 255, 127 / 255, 0.1, 0.9,
  ...Array.from({ length: 40 }, () => rand() * 2 - 0.5),
];

const hexToRgb = hexCases.map((h) => {
  const { r, g, b } = dml.hexToRgb(h);
  return [h, [bits(r), bits(g), bits(b)]];
});
const rgbInputs = [
  [0, 0, 0], [255, 255, 255], [256, -1, 128.5], [127.5, 128.5, -0.5],
  [NaN, 0, 255], [Infinity, -Infinity, 12], [300, 300, 300], [-300, 1, 2],
  [0.4, 0.5, 0.6], [254.5, 255.5, 1e9],
  ...Array.from({ length: 60 }, () => [
    rand() * 600 - 200,
    rand() * 600 - 200,
    rand() * 600 - 200,
  ]),
];
const rgbToHex = rgbInputs.map(([r, g, b]) => [[bits(r), bits(g), bits(b)], dml.rgbToHex(r, g, b)]);
const applyTint = hexCases.flatMap((h) =>
  factors.slice(0, 24).map((f) => [h, bits(f), dml.applyTint(h, f)]),
);
const applyShade = hexCases.flatMap((h) =>
  factors.slice(0, 24).map((f) => [h, bits(f), dml.applyShade(h, f)]),
);
const tintShadeHex = hexCases.slice(0, 40).flatMap((h) =>
  factors.slice(0, 16).flatMap((f) => [
    [h, 'tint', bits(f), dml.getThemeTintShadeHex(h, 'tint', f)],
    [h, 'shade', bits(f), dml.getThemeTintShadeHex(h, 'shade', f)],
  ]),
);

const slotNames = [
  'dk1', 'lt1', 'dk2', 'lt2', 'accent1', 'accent6', 'hlink', 'folHlink',
  'dark1', 'light1', 'dark2', 'light2', 'hyperlink', 'followedHyperlink',
  'background1', 'text1', 'background2', 'text2', 'tx1', 'tx2', 'bg1', 'bg2',
  'ACCENT1', 'Accent1', 'DK1', 'FOLHLINK', 'folhlink', 'HYPERLINK', 'Text1',
  '', 'unknown', 'accent7', ' dk1', 'dk1 ', 'auto', 'FF0000',
];
const slot = slotNames.map((s) => [s, dml.resolveThemeColorSlot(s)]);

const themes: unknown[] = [
  null,
  {},
  { colorScheme: null },
  { colorScheme: {} },
  { colorScheme: { accent1: '112233', dk1: '', lt1: 'abcdef' } },
  {
    colorScheme: {
      dk1: '010203', lt1: 'FEFEFE', dk2: '101010', lt2: '202020',
      accent1: 'FF0000', accent2: '00FF00', accent3: '0000FF',
      accent4: 'FFFF00', accent5: 'FF00FF', accent6: '00FFFF',
      hlink: '123456', folHlink: '654321',
    },
  },
  { colorScheme: { accent1: '#aabbcc', accent2: 'xyz' } },
];
const themeValue = themes.flatMap((theme) =>
  [...slotNames, 'bogus'].map((s) => [
    theme,
    s,
    dml.getThemeColorValue(theme as never, s as never),
  ]),
);

const colorValues: unknown[] = [
  null,
  {},
  { auto: true },
  { auto: false },
  { rgb: 'FF0000' },
  { rgb: 'ff0000' },
  { rgb: '#00FF00' },
  { rgb: 'auto' },
  { rgb: '' },
  { rgb: '12345' },
  { rgb: 'GGGGGG' },
  { themeColor: 'accent1' },
  { themeColor: 'dk1', themeTint: '80' },
  { themeColor: 'accent2', themeShade: '40' },
  { themeColor: 'accent3', themeTint: 'FF', themeShade: '00' },
  { themeColor: 'accent3', themeTint: '', themeShade: '80' },
  { themeColor: 'accent4', themeTint: 'zz' },
  { themeColor: 'accent4', themeTint: '0x80' },
  { themeColor: 'accent5', themeTint: '-80' },
  { themeColor: 'accent5', themeShade: '1FF' },
  { themeColor: 'bogus', rgb: 'ABCDEF' },
  { themeColor: 'bogus' },
  { themeColor: 'background1' },
  { themeColor: 'text2', themeTint: 'CC' },
  { themeColor: '', rgb: '111111' },
  { rgb: '000000' },
  { rgb: 'FFFFFF' },
  { rgb: '0A0A0A' },
  { rgb: 'F0F0F0' },
  { rgb: '##FF0000' },
];
for (let i = 0; i < 40; i++) {
  colorValues.push({
    ...(rand() < 0.7 ? { rgb: pick(hexCases) } : {}),
    ...(rand() < 0.5 ? { themeColor: pick(slotNames) } : {}),
    ...(rand() < 0.4 ? { themeTint: pick(['00', '40', '80', 'CC', 'FF', 'zz', '']) } : {}),
    ...(rand() < 0.3 ? { themeShade: pick(['00', '40', '80', 'BF', 'FF']) } : {}),
    ...(rand() < 0.1 ? { auto: true } : {}),
  });
}
const resolveCases = colorValues.flatMap((c) =>
  themes.map((theme) => [
    c,
    theme,
    color.resolveColor(c as never, theme as never),
    color.resolveColorToHex(c as never, theme as never) ?? null,
    color.resolveShadingColor(c as never, theme as never),
    color.isBlack(c as never, theme as never),
    color.isWhite(c as never, theme as never),
    color.getContrastingColor(c as never, theme as never),
  ]),
);
const percents = [0, 10, 50, 80, 100, 150, -20, NaN, Infinity, 33.3];
const darkenLighten = colorValues.slice(0, 30).flatMap((c) =>
  percents.map((p) => [
    c,
    bits(p),
    color.darkenColor(c as never, themes[5] as never, p),
    color.lightenColor(c as never, themes[5] as never, p),
  ]),
);
const ratios = [0, 0.5, 1, 1.5, -0.5, NaN, Infinity, 0.25];
const blend = colorValues.slice(0, 24).flatMap((c1, i) =>
  ratios.map((r) => [
    c1,
    colorValues[(i * 7 + 3) % colorValues.length],
    bits(r),
    color.blendColors(
      c1 as never,
      colorValues[(i * 7 + 3) % colorValues.length] as never,
      r,
      themes[5] as never,
    ),
  ]),
);
const colorsEqual = colorValues.slice(0, 30).flatMap((c1, i) => [
  [c1, c1, themes[5], color.colorsEqual(c1 as never, c1 as never, themes[5] as never)],
  [
    c1,
    colorValues[(i + 5) % colorValues.length],
    null,
    color.colorsEqual(c1 as never, colorValues[(i + 5) % colorValues.length] as never, null),
  ],
  [c1, null, null, color.colorsEqual(c1 as never, null, null)],
]);

const highlightNames = [
  null, '', 'none', 'yellow', 'cyan', 'darkBlue', 'lightGray', 'black',
  'white', 'magenta', 'Yellow', 'YELLOW', 'unknown', 'darkgray', ' red',
];
const highlight = highlightNames.map((h) => [
  h,
  color.resolveHighlightColor(h ?? undefined),
]);
const highlightToCss = [...highlightNames.filter((h) => h !== null), 'FF0000', '#FF0000', ''].map(
  (h) => [h, color.resolveHighlightToCss(h as string)],
);
const ensureHex = ['', '#', 'FF0000', '#FF0000', '##FF', 'red'].map((h) => [
  h,
  color.ensureHexPrefix(h),
]);

const parseInputs: (string | null)[] = [
  null, '', ' ', 'auto', 'AUTO', ' auto ', 'accent1', 'ACCENT1', 'folHlink',
  'FOLHLINK', 'background1', 'FF0000', '#ff0000', 'F00', '#f00', 'FF00',
  'FF00000', 'GGGGGG', '12345', '12', '1', 'xyz', '\uFEFFauto\uFEFF',
  '\u00A0FF0000\u3000', 'ßßß', 'ﬀﬀ', '#', '##FF0000', 'dark1', 'hyperlink',
  ...hexCases.slice(0, 30),
];
const parseColor = parseInputs.map((s) => [
  s,
  color.parseColorString(s ?? undefined) ?? null,
]);
const createTheme = ['accent1', 'dk1', 'folHlink'].flatMap((slotName) =>
  [null, 0, 1, 0.5, 0.25, 0.999, 0.001, -0.5, 1.5, NaN].flatMap((tint) =>
    [null, 0.5].map((shade) => [
      slotName,
      tint === null ? null : bits(tint),
      shade === null ? null : bits(shade),
      color.createThemeColor(slotName as never, tint ?? undefined, shade ?? undefined),
    ]),
  ),
);
const createRgb = hexCases.slice(0, 30).map((h) => [h, color.createRgbColor(h)]);

const matrix = [null, {}, { accent1: '112233' }, themes[5] && (themes[5] as { colorScheme: unknown }).colorScheme, { lt1: '', dk1: 'abcdef' }].map(
  (scheme) => [scheme, dml.generateThemeTintShadeMatrix(scheme as never)],
);

const fontFamilies: unknown[] = [
  {},
  { ascii: 'Arial' },
  { asciiTheme: 'minorHAnsi' },
  { ascii: 'Calibri', asciiTheme: 'minorHAnsi', hint: 'eastAsia' },
  { hAnsi: 'Times', eastAsia: 'MS Mincho', cs: 'Traditional Arabic' },
  { hAnsiTheme: 'majorHAnsi', eastAsiaTheme: 'majorEastAsia', csTheme: 'majorBidi' },
  { ascii: '', hAnsi: '' },
  { ascii: 'A', extraKey: 42, other: 'x' },
  { hint: 'cs' },
  { eastAsia: 'SimSun', eastAsiaTheme: 'minorEastAsia', custom: [1, 2] },
];
const mergeFont = [null, ...fontFamilies].flatMap((target) =>
  fontFamilies.map((source) => [
    target,
    source,
    mergeFontFamily(target as never, source as never),
  ]),
);

const golden = {
  hexToRgb,
  rgbToHex,
  applyTint,
  applyShade,
  tintShadeHex,
  slot,
  themeValue,
  resolveCases,
  darkenLighten,
  blend,
  colorsEqual,
  highlight,
  highlightToCss,
  ensureHex,
  parseColor,
  createTheme,
  createRgb,
  matrix,
  mergeFont,
};
await Bun.write(new URL('./color-font-golden.json', import.meta.url), JSON.stringify(golden));
const counts = Object.fromEntries(
  Object.entries(golden).map(([k, v]) => [k, (v as unknown[]).length]),
);
console.log(counts, 'total', Object.values(counts).reduce((a, b) => a + b, 0));
