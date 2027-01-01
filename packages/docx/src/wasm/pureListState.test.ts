import { beforeAll, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import {
  createBulletListState,
  createDefaultListState,
  createNumberedListState,
  getNextIndentLevel,
  getPreviousIndentLevel,
  isAnyListState,
  isBulletListState,
  isNumberedListState,
  toggleListType,
  type ListState,
  type ListType,
} from './pureListState';
import { preloadPureUtilsWasm } from './pureUtils';
import { engineKind } from './engineParse';

// Boundary parity: the list subset of the frozen batch-3 golden
// (generated from the TS originals, now a re-export shim) replayed
// through the real wasm boundary. Numbers are f64 bit patterns (hex)
// so NaN/Infinity/-0 compare exactly. Run with `bun test --isolate`
// like the other wasm routing tests.
const golden = JSON.parse(
  readFileSync(
    resolve(
      import.meta.dir,
      '../../../../crates/docx-parse/tests/fixtures/table-list-formatting-golden.json'
    ),
    'utf8'
  )
) as Record<string, never[]>;

const view = new DataView(new ArrayBuffer(8));
const fromBits = (hex: string): number => {
  view.setBigUint64(0, BigInt(`0x${hex}`));
  return view.getFloat64(0);
};
const sameNumber = (actual: number, expectedHex: string) => {
  const expected = fromBits(expectedHex);
  expect(Object.is(actual, expected) || (Number.isNaN(actual) && Number.isNaN(expected))).toBe(
    true
  );
};

type EncodedState = {
  type: ListType;
  level: string;
  isInList: boolean;
  numId: string | null;
} | null;

const decodeState = (encoded: EncodedState): ListState | undefined =>
  encoded === null
    ? undefined
    : {
        type: encoded.type,
        level: fromBits(encoded.level),
        isInList: encoded.isInList,
        numId: encoded.numId === null ? undefined : fromBits(encoded.numId),
      };

const expectState = (actual: ListState, expected: EncodedState) => {
  expect(expected).not.toBeNull();
  const want = expected as NonNullable<EncodedState>;
  expect(actual.type).toBe(want.type);
  sameNumber(actual.level, want.level);
  expect(actual.isInList).toBe(want.isInList);
  if (want.numId === null) {
    expect(actual.numId).toBeUndefined();
  } else {
    sameNumber(actual.numId as number, want.numId);
  }
  // The golden cannot distinguish an absent `numId` key from an
  // `undefined` one; the originals set the key for bullet/numbered
  // states and omit it for the default state.
  expect('numId' in actual).toBe(want.type !== 'none');
};

beforeAll(async () => {
  if (engineKind !== 'native') {
    await preloadPureUtilsWasm(
      new Uint8Array(readFileSync(resolve(import.meta.dir, 'generated/parse/docx_parse_bg.wasm')))
    );
  }
});

test('create*ListState matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.listCreate as {
    level: string;
    numId: string | null;
    bullet: EncodedState;
    numbered: EncodedState;
  }[]) {
    const level = fromBits(c.level);
    const numId = c.numId === null ? undefined : fromBits(c.numId);
    expectState(createBulletListState(level, numId), c.bullet);
    expectState(createNumberedListState(level, numId), c.numbered);
    checked++;
  }
  expect(checked).toBe(60);
  expectState(createDefaultListState(), {
    type: 'none',
    level: '0000000000000000',
    isInList: false,
    numId: null,
  });
});

test('list predicates match the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.listPredicates as {
    state: EncodedState;
    bullet: boolean;
    numbered: boolean;
    any: boolean;
  }[]) {
    const state = decodeState(c.state);
    expect(isBulletListState(state)).toBe(c.bullet);
    expect(isNumberedListState(state)).toBe(c.numbered);
    expect(isAnyListState(state)).toBe(c.any);
    checked++;
  }
  expect(checked).toBe(9);
});

test('indent levels match the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.listIndent as { level: string; next: string; previous: string }[]) {
    const level = fromBits(c.level);
    sameNumber(getNextIndentLevel(level), c.next);
    sameNumber(getPreviousIndentLevel(level), c.previous);
    checked++;
  }
  expect(checked).toBe(52);
});

test('toggleListType matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.listToggle as {
    state: EncodedState;
    targetType: ListType;
    expected: EncodedState;
  }[]) {
    expectState(toggleListType(decodeState(c.state), c.targetType), c.expected);
    checked++;
  }
  expect(checked).toBe(27);
});
