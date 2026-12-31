import { beforeAll, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import {
  mergeParagraphFormatting,
  mergeStyleRunFormatting,
  mergeTextFormatting,
} from './pureFormattingMerge';
import { preloadPureUtilsWasm } from './pureUtils';
import { engineKind } from './engineParse';

// Boundary parity: the formatting subset of the frozen batch-3 golden
// (generated from the deleted TS originals) replayed through the real
// wasm boundary. Run with `bun test --isolate` like the other wasm
// routing tests.
type MergeCase = { target: unknown; source: unknown; expected: unknown };
const golden = JSON.parse(
  readFileSync(
    resolve(
      import.meta.dir,
      '../../../../crates/docx-parse/tests/fixtures/table-list-formatting-golden.json'
    ),
    'utf8'
  )
) as Record<string, MergeCase[]>;

beforeAll(async () => {
  if (engineKind !== 'native') {
    await preloadPureUtilsWasm(
      new Uint8Array(readFileSync(resolve(import.meta.dir, 'generated/parse/docx_parse_bg.wasm')))
    );
  }
});

test('mergeTextFormatting matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.mergeTextFormatting) {
    expect(
      mergeTextFormatting(c.target as never, c.source as never) ?? null
    ).toEqual(c.expected as never);
    checked++;
  }
  expect(checked).toBe(409);
});

test('mergeStyleRunFormatting matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.mergeStyleRunFormatting) {
    expect(
      mergeStyleRunFormatting(c.target as never, c.source as never) ?? null
    ).toEqual(c.expected as never);
    checked++;
  }
  expect(checked).toBe(255);
});

test('mergeParagraphFormatting matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.mergeParagraphFormatting) {
    expect(
      mergeParagraphFormatting(c.target as never, c.source as never) ?? null
    ).toEqual(c.expected as never);
    checked++;
  }
  expect(checked).toBe(406);
});
