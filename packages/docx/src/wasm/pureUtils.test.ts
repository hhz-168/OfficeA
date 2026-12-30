import { beforeAll, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import {
  AUTO_PARAGRAPH_SPACING_PX,
  PIXELS_PER_INCH,
  TWIPS_PER_INCH,
  clamp,
  eighthsToPixels,
  emuToPixels,
  emuToTwips,
  formatPx,
  halfPointsToPixels,
  halfPointsToPoints,
  pixelsToEmu,
  pixelsToTwips,
  pointsToHalfPoints,
  pointsToPixels,
  preloadPureUtilsWasm,
  roundPixels,
  sanitizeHref,
  twipsToEmu,
  twipsToPixels,
  xmlText,
} from './pureUtils';
import { engineKind } from './engineParse';

// Boundary parity: the frozen golden (generated from the deleted TS
// originals) replayed through the real wasm boundary. Run with
// `bun test --isolate` like the other wasm routing tests.
const golden = JSON.parse(
  readFileSync(
    resolve(import.meta.dir, '../../../../crates/docx-parse/tests/fixtures/pure-utils-golden.json'),
    'utf8'
  )
) as {
  numeric: Record<string, [string, string][]>;
  formatPx: [string, string][];
  xml: [number[], number[]][];
  href: [string | null, string | null][];
};

const view = new DataView(new ArrayBuffer(8));
function fromBits(hex: string): number {
  view.setBigUint64(0, BigInt(`0x${hex}`));
  return view.getFloat64(0);
}

beforeAll(async () => {
  if (engineKind !== 'native') {
    await preloadPureUtilsWasm(
      new Uint8Array(readFileSync(resolve(import.meta.dir, 'generated/parse/docx_parse_bg.wasm')))
    );
  }
});

test('constants stay readable without preload semantics', () => {
  expect(PIXELS_PER_INCH).toBe(96);
  expect(TWIPS_PER_INCH).toBe(1440);
  expect(AUTO_PARAGRAPH_SPACING_PX).toBe(14);
});

test('numeric utils match the frozen golden through the wasm boundary', () => {
  const unary: Record<string, (n: number) => number> = {
    emuToPixels,
    pixelsToEmu,
    pointsToPixels,
    twipsToPixels,
    pixelsToTwips,
    emuToTwips,
    twipsToEmu,
    halfPointsToPixels,
    halfPointsToPoints,
    pointsToHalfPoints,
    eighthsToPixels,
  };
  let checked = 0;
  for (const [name, fn] of Object.entries(unary)) {
    for (const [input, expected] of golden.numeric[name]) {
      expect(Object.is(fn(fromBits(input)), fromBits(expected))).toBe(true);
      checked++;
    }
  }
  expect(emuToPixels(null)).toBe(0);
  expect(emuToPixels(undefined)).toBe(0);
  for (const [args, expected] of golden.numeric.roundPixels) {
    const [px, dp] = args.split(',').map(fromBits);
    expect(Object.is(roundPixels(px, dp), fromBits(expected))).toBe(true);
    checked++;
  }
  for (const key of ['clamp', 'clampNaN']) {
    for (const [args, expected] of golden.numeric[key]) {
      const [value, min, max] = args.split(',').map(fromBits);
      expect(Object.is(clamp(value, min, max), fromBits(expected))).toBe(true);
      checked++;
    }
  }
  expect(checked).toBeGreaterThan(3000);
});

test('formatPx matches the frozen golden', () => {
  for (const [input, expected] of golden.formatPx) {
    expect(formatPx(fromBits(input))).toBe(expected);
  }
});

test('xmlText matches the frozen golden, lone surrogates removed', () => {
  const fromUnits = (units: number[]) => String.fromCharCode(...units);
  for (const [input, expected] of golden.xml) {
    expect(xmlText(fromUnits(input))).toBe(fromUnits(expected));
  }
  expect(xmlText('a\uD800b\uDC00c')).toBe('abc');
  expect(xmlText('a\uD83D\uDE00b')).toBe('a\uD83D\uDE00b');
});

test('sanitizeHref matches the frozen golden and returns the original string', () => {
  for (const [input, expected] of golden.href) {
    expect(sanitizeHref(input) ?? null).toBe(expected);
  }
  expect(sanitizeHref(undefined)).toBeUndefined();
  // Lone surrogate survives because Rust only verdicts; facade returns input.
  expect(sanitizeHref('foo\uD800.html')).toBe('foo\uD800.html');
  expect(sanitizeHref('javascript:alert(1)')).toBeUndefined();
});
