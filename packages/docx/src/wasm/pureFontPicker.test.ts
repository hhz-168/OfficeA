import { beforeAll, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { excludeFontsByName, selectRenderableFonts } from './pureFontPicker';
import { normalizeFontFamilies, type FontOption } from './pureFontOptions';
import { resolveFontFamily } from '../utils/fontResolver';
import { preloadPureUtilsWasm } from './pureUtils';
import { engineKind } from './engineParse';

// Boundary parity: the frozen batch-5 golden font-picker sections
// (generated from the TS originals, now shims) replayed through the
// real wasm boundary. Run with `bun test --isolate` like the other
// wasm routing tests. The golden must not be regenerated from
// Rust/facade output. `fontFamily` in the golden is the injected
// `css:<name>` lookup; the facade fills it via `resolveFontFamily`,
// checked separately below.
type Golden = {
  selectFonts: {
    names: string[];
    embedded: string[];
    exclude: string[];
    renderable: string[];
    expected: FontOption[];
  }[];
  excludeFonts: {
    fonts: FontOption[] | null;
    absent: boolean;
    existing: string[];
    expected: FontOption[];
  }[];
  normalizeFonts: {
    input: (string | FontOption)[] | null;
    absent: boolean;
    dev: boolean;
    expected: FontOption[] | null;
    warnings: string[];
  }[];
};

const golden = JSON.parse(
  readFileSync(
    resolve(
      import.meta.dir,
      '../../../../crates/docx-parse/tests/fixtures/comment-style-fontpicker-golden.json'
    ),
    'utf8'
  )
) as Golden;

beforeAll(async () => {
  if (engineKind !== 'native') {
    await preloadPureUtilsWasm(
      new Uint8Array(readFileSync(resolve(import.meta.dir, 'generated/parse/docx_parse_bg.wasm')))
    );
  }
});

test('font picker matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.selectFonts) {
    const actual = selectRenderableFonts(c.names, {
      embeddedFamilies: new Set(c.embedded),
      exclude: c.exclude,
      canRender: (name) => c.renderable.includes(name),
    });
    expect(actual.map((f) => ({ ...f, fontFamily: `css:${f.name}` }))).toEqual(c.expected);
    for (const f of actual) {
      expect(f.fontFamily).toBe(resolveFontFamily(f.name).cssFallback);
    }
    checked++;
  }
  for (const c of golden.excludeFonts) {
    const fonts = c.absent ? undefined : (c.fonts as FontOption[]);
    const actual = excludeFontsByName(fonts, c.existing);
    expect(actual).toEqual(c.expected);
    for (const f of actual) expect(fonts).toContain(f);
    checked++;
  }
  expect(checked).toBe(142);
});

test('font options normaliser matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  const originalEnv = process.env.NODE_ENV;
  const originalWarn = console.warn;
  try {
    for (const c of golden.normalizeFonts) {
      process.env.NODE_ENV = c.dev ? 'development' : 'production';
      const warnings: string[] = [];
      console.warn = (...args: unknown[]) => warnings.push(args.join(' '));
      const input = c.absent ? undefined : (c.input as (string | FontOption)[]);
      const actual = normalizeFontFamilies(input);
      expect(actual ?? null).toEqual(c.expected);
      expect(warnings).toEqual(c.warnings);
      if (actual && input) {
        actual.forEach((f, i) => {
          if (typeof input[i] !== 'string') expect(f).toBe(input[i] as FontOption);
        });
      }
      checked++;
    }
  } finally {
    process.env.NODE_ENV = originalEnv;
    console.warn = originalWarn;
  }
  expect(checked).toBe(96);
});
