import { beforeAll, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import {
  createDefaultFindOptions,
  createSearchPattern,
  escapeRegexString,
  findAllMatches,
  findInDocument,
  findInParagraph,
  getDefaultHighlightOptions,
  getMatchCountText,
  isEmptySearch,
  replaceAllInContent,
  replaceFirstInContent,
  type FindOptions,
  type FindResult,
} from './pureFindReplace';
import { preloadPureUtilsWasm } from './pureUtils';
import { engineKind } from './engineParse';

// Boundary parity: the frozen batch-6 golden find-replace sections
// (generated from the TS original, now a shim) replayed through the
// real wasm boundary. Run with `bun test --isolate` like the other
// wasm routing tests. The golden must not be regenerated from
// Rust/facade output. `useRegex` execution stays JS glue and is
// checked separately below; the golden patterns section only carries
// source/flags.
type Golden = {
  findAll: { content: string; search: string; options: FindOptions; out: unknown }[];
  replaceAll: {
    content: string;
    search: string;
    replace: string;
    options: FindOptions;
    out: unknown;
  }[];
  replaceFirst: {
    content: string;
    search: string;
    replace: string;
    options: FindOptions;
    startIndex: number;
    out: unknown;
  }[];
  patterns: {
    search: string;
    options: FindOptions;
    out: { source: string; flags: string } | null;
  }[];
  misc: {
    defaults: unknown;
    highlight: unknown;
    escaped: string[];
    countText: string[];
    emptySearch: boolean[];
  };
  findParagraph: {
    paragraph: unknown;
    search: string;
    options: FindOptions;
    paragraphIndex: number;
    out: unknown;
  }[];
  findDocument: { document: unknown; search: string; options: FindOptions; out: unknown }[];
};

const golden = JSON.parse(
  readFileSync(
    resolve(import.meta.dir, '../../../../crates/docx-parse/tests/fixtures/find-font-golden.json'),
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

test('find/replace matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.findAll) {
    expect(findAllMatches(c.content, c.search, c.options)).toEqual(c.out);
    checked++;
  }
  for (const c of golden.replaceAll) {
    expect(replaceAllInContent(c.content, c.search, c.replace, c.options)).toEqual(c.out);
    checked++;
  }
  for (const c of golden.replaceFirst) {
    expect(
      replaceFirstInContent(c.content, c.search, c.replace, c.options, c.startIndex)
    ).toEqual(c.out);
    checked++;
  }
  for (const c of golden.patterns) {
    const pattern = createSearchPattern(c.search, c.options);
    expect(pattern ? { source: pattern.source, flags: pattern.flags } : null).toEqual(c.out);
    checked++;
  }
  expect(createDefaultFindOptions()).toEqual(golden.misc.defaults);
  expect(getDefaultHighlightOptions()).toEqual(golden.misc.highlight);
  const searches = [
    'hello', 'aa', 'cat', 'a.b', 'istanbul', 'İ', 'secret', 'ſ', 'kelvin', 'K',
    'strasse', 'straße', '😀', 'smile', 'word', 'here', '', 'x', 'the', '123',
    "it's", 'ünïcödé', 'a*b', ' ', 'é',
  ];
  searches.forEach((s, i) => expect(escapeRegexString(s)).toBe(golden.misc.escaped[i]));
  const results = [
    null,
    { matches: [], totalCount: 0, currentIndex: 0 },
    { matches: [], totalCount: 1, currentIndex: 0 },
    { matches: [], totalCount: 5, currentIndex: 2 },
    { matches: [], totalCount: 2.5, currentIndex: 0.5 },
  ] as Array<FindResult | null>;
  results.forEach((r, i) => expect(getMatchCountText(r)).toBe(golden.misc.countText[i]));
  ['', ' ', '\t\n', ' x ', '　', '﻿'].forEach((s, i) =>
    expect(isEmptySearch(s)).toBe(golden.misc.emptySearch[i])
  );
  checked += 2 + searches.length + results.length + 6;
  for (const c of golden.findParagraph) {
    expect(findInParagraph(c.paragraph, c.search, c.options, c.paragraphIndex)).toEqual(c.out);
    checked++;
  }
  for (const c of golden.findDocument) {
    expect(findInDocument(c.document, c.search, c.options)).toEqual(c.out);
    checked++;
  }
  expect(checked).toBe(3680 + 2 + 25 + 5 + 6);
});

test('useRegex execution stays JS glue', () => {
  const options = { matchCase: false, matchWholeWord: false, useRegex: true };
  expect(replaceAllInContent('a1 b22', '\\d+', '[$&]', options)).toBe('a[1] b[22]');
  expect(replaceAllInContent('abc', '(', 'x', options)).toBe('abc');
  expect(createSearchPattern('(', options)).toBeNull();
});
