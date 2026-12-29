// Regenerates find-font-golden.json from the TS originals:
//   bun crates/docx-parse/tests/fixtures/generate-find-font-golden.ts
// fontResolver imports @betteroffice/fonts/remote; that module is mocked
// with the real substitutes table so only the built bundle is bypassed.
// scrollToMatch (DOM) and useRegex execution are not measured.
import { mock } from 'bun:test';

mock.module('@betteroffice/fonts/remote', () =>
  import('../../../../packages/fonts/src/substitutes')
);

const find = await import('../../../../packages/docx/src/utils/findReplace');
const resolver = await import('../../../../packages/docx/src/utils/fontResolver');
const extractor = await import('../../../../packages/docx/src/utils/fontExtractor');
const substitutes = await import('../../../../packages/fonts/src/substitutes');

let state = 0x66_6;
const rand = () => {
  state = (state + 0x6d2b79f5) | 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const pick = <T,>(xs: readonly T[]): T => xs[Math.floor(rand() * xs.length)];
const int = (lo: number, hi: number) => lo + Math.floor(rand() * (hi - lo + 1));

// --- findReplace -------------------------------------------------------------
const optSets = [
  { matchCase: false, matchWholeWord: false },
  { matchCase: true, matchWholeWord: false },
  { matchCase: false, matchWholeWord: true },
  { matchCase: true, matchWholeWord: true },
  { matchCase: false, matchWholeWord: false, useRegex: true },
];
const contents = [
  'Hello hello HELLO', 'aaa aaaa', 'cat scatter cat.', 'a.b aXb a*b',
  'İstanbul istanbul İSTANBUL', 'ſecret SECRET secret', 'Kelvin KELVIN kelvin',
  'straße STRASSE', '😀 smile 😀smile', 'word_word word-word word',
  'tabs\tand\nnewlines here', '', 'x', 'aaaa', 'Ünïcödé ünïcödé',
  'the THE The tHe', '123 1234 a123 123a', "it's its IT'S",
];
const searches = [
  'hello', 'aa', 'cat', 'a.b', 'istanbul', 'İ', 'secret', 'ſ', 'kelvin', 'K',
  'strasse', 'straße', '😀', 'smile', 'word', 'here', '', 'x', 'the', '123',
  "it's", 'ünïcödé', 'a*b', ' ', 'é',
];
const findAll: unknown[] = [];
for (const content of contents) {
  for (const search of searches) {
    for (const options of optSets.slice(0, 4)) {
      findAll.push({
        content, search, options,
        out: find.findAllMatches(content, search, options),
      });
    }
  }
}
const tokens = ['foo', 'Bar', ' ', 'cat', '.', '😀', 'İ', 'ſ', '_x', '9'];
for (let i = 0; i < 160; i++) {
  const content = Array.from({ length: int(1, 8) }, () => pick(tokens)).join(pick(['', ' ', '-']));
  const search = pick(tokens);
  const options = pick(optSets.slice(0, 4));
  findAll.push({ content, search, options, out: find.findAllMatches(content, search, options) });
}

const replaceTexts = ['X', '$$', '$&', '$`', "$'", '$1', '$<name>', 'a$b', '$$&', '$', ''];
const replaceAll: unknown[] = [];
for (const content of contents) {
  for (const search of ['hello', 'aa', 'cat', 'the', '😀', '']) {
    for (const replace of replaceTexts) {
      const options = pick(optSets.slice(0, 4));
      replaceAll.push({
        content, search, replace, options,
        out: find.replaceAllInContent(content, search, replace, options),
      });
    }
  }
}

const replaceFirst: unknown[] = [];
for (const content of contents) {
  for (const startIndex of [0, 1, 3, 6, 100, -5, 2.5]) {
    const options = pick(optSets.slice(0, 4));
    replaceFirst.push({
      content, search: 'hello', replace: 'bye!', options, startIndex,
      out: find.replaceFirstInContent(content, 'hello', 'bye!', options, startIndex),
    });
    replaceFirst.push({
      content, search: 'aa', replace: 'b', options, startIndex,
      out: find.replaceFirstInContent(content, 'aa', 'b', options, startIndex),
    });
  }
}

const patterns: unknown[] = [];
for (const search of [...searches, 'a+b', '(x)', '[a-z]+', '\\d+']) {
  for (const options of optSets) {
    const pattern = find.createSearchPattern(search, options);
    patterns.push({
      search, options,
      out: pattern ? { source: pattern.source, flags: pattern.flags } : null,
    });
  }
}

const misc = {
  defaults: find.createDefaultFindOptions(),
  highlight: find.getDefaultHighlightOptions(),
  escaped: searches.map((s) => find.escapeRegexString(s)),
  countText: [
    null,
    { matches: [], totalCount: 0, currentIndex: 0 },
    { matches: [], totalCount: 1, currentIndex: 0 },
    { matches: [], totalCount: 5, currentIndex: 2 },
    { matches: [], totalCount: 2.5, currentIndex: 0.5 },
  ].map((r) => find.getMatchCountText(r as never)),
  emptySearch: ['', ' ', '\t\n', ' x ', '　', '﻿'].map((s) => find.isEmptySearch(s)),
};

function run(text: string, font?: string) {
  return {
    type: 'run',
    formatting: font ? { fontFamily: { ascii: font } } : undefined,
    content: [{ type: 'text', text }],
  };
}
const paragraphs: unknown[] = [
  { type: 'paragraph', content: [run('Hello '), run('world hello')] },
  {
    type: 'paragraph',
    content: [
      run('a\tb'),
      { type: 'run', content: [{ type: 'tab' }, { type: 'text', text: 'cat' }, { type: 'break', breakType: 'textWrapping' }, { type: 'text', text: 'cat' }, { type: 'break', breakType: 'page' }] },
      { type: 'hyperlink', children: [run(' link cat'), { type: 'bookmark' }] },
      { type: 'bookmark' },
    ],
  },
  { type: 'paragraph', content: [] },
  { type: 'paragraph' },
  null,
  { type: 'paragraph', content: [run('😀😀 x😀')] },
];
const findParagraph: unknown[] = [];
paragraphs.forEach((paragraph, i) => {
  for (const search of ['hello', 'cat', '😀', 'a', '']) {
    for (const options of optSets.slice(0, 4)) {
      findParagraph.push({
        paragraph, search, options, paragraphIndex: i,
        out: find.findInParagraph(paragraph as never, search, options, i),
      });
    }
  }
});
const documents: unknown[] = [
  { package: { document: { content: [...paragraphs.slice(0, 3), { type: 'table', rows: [{ cells: [{ content: [paragraphs[0]] }] }] }, paragraphs[5]] } } },
  { package: {} },
  {},
  null,
  { package: { document: { content: [] } } },
];
const findDocument: unknown[] = [];
for (const document of documents) {
  for (const search of ['hello', 'cat', '']) {
    const options = pick(optSets.slice(0, 4));
    findDocument.push({
      document, search, options,
      out: find.findInDocument(document as never, search, options),
    });
  }
}

// --- fontResolver ------------------------------------------------------------
const fontNames = [
  ...Object.keys(substitutes.WORD_FAMILY_SUBSTITUTES),
  'Calibri', ' CALIBRI ', 'Times New Roman', 'PMingLiU', 'Microsoft JhengHei',
  'Meiryo', 'Yu Gothic', 'DFKai-SB', 'Unknown Font', 'My Mono Font', 'Fancy Script',
  'Comic Neue', 'Some Serif', 'SansSerif Pro', 'sans-serif', 'serif', 'monospace',
  'cursive', 'fantasy', 'system-ui', 'SERIF', '', ' ', 'A"B', 'A\\B', 'A\nB', 'A\rB',
  'A\fB', "O'Neil", 'Font (Pro)', 'Font,Name', 'ＭＳ 明朝', '新細明體', '微軟正黑體',
  'toString', 'constructor', 'hasOwnProperty', '__proto__', 'valueOf',
  'Handwritten', 'Brush Script', 'Terminal', 'Code New', 'Baskerville', '明體宋',
  'Lucida Sans', 'Century Gothic', 'Book Antiqua', 'Palatino Linotype', 'Garamond',
  'Impact', 'Verdana', 'Tahoma', 'Trebuchet MS', 'Georgia', 'Consolas', 'Lucida Console',
];
const resolveFamily = fontNames.map((name) => ({ name, out: resolver.resolveFontFamily(name) }));
const hasGoogle = fontNames.map((name) => ({ name, out: resolver.hasGoogleFontEquivalent(name) }));
const googleEquiv = fontNames.map((name) => ({ name, out: resolver.getGoogleFontEquivalent(name) }));
const substitute = fontNames.map((name) => ({
  name,
  out: substitutes.resolveWordFamilySubstitute(name) ?? null,
}));
const googleLoad = [
  ['Calibri', 'Arial', 'Calibri', 'Unknown', 'Cambria'],
  [],
  ['PMingLiU', '新細明體', 'Meiryo', 'MS Gothic'],
  fontNames.slice(0, 30),
].map((fonts) => ({ fonts, out: resolver.getGoogleFontsToLoad(fonts) }));
const buildString = [
  { fonts: ['Calibri', 'Arial'], category: 'sans-serif' },
  { fonts: ['Times New Roman'], category: 'serif' },
  { fonts: [], category: 'monospace' },
  { fonts: ['serif', 'Georgia'], category: 'serif' },
  { fonts: ['SERIF'], category: 'serif' },
  { fonts: ['A B', "O'Neil", 'cursive'], category: 'cursive' },
  { fonts: ['system-ui'], category: 'system-ui' },
].map(({ fonts, category }) => ({
  fonts, category,
  out: resolver.buildFontFamilyString(fonts, category as never),
}));
const schemes: unknown[] = [
  undefined,
  {},
  { majorFont: { latin: 'Calibri Light', ea: '新細明體', cs: 'Traditional Arabic' }, minorFont: { latin: 'Calibri' } },
  { majorFont: { ea: '' }, minorFont: null },
  { minorFont: { cs: 'CS Font' } },
];
const themeFont: unknown[] = [];
for (const scheme of schemes) {
  for (const ref of ['majorAscii', 'minorHAnsi', 'majorEastAsia', 'minorEa', 'majorCs', 'minorBidi', 'MAJOR', 'ea', 'cs', 'latin', '']) {
    themeFont.push({
      ref, scheme: scheme ?? null,
      out: resolver.resolveThemeFont(ref, scheme as never),
    });
  }
}

// --- fontExtractor -----------------------------------------------------------
function styledRun(text: string, fonts: Record<string, string>) {
  return { type: 'run', formatting: { fontFamily: fonts }, content: [{ type: 'text', text }] };
}
const bodyBlocks: unknown[] = [
  {
    type: 'paragraph',
    formatting: { runProperties: { fontFamily: { ascii: 'ParaFont' } } },
    content: [
      styledRun('a', { ascii: 'Calibri', hAnsi: 'Arial', eastAsia: '新細明體', cs: 'CS1' }),
      { type: 'hyperlink', children: [styledRun('b', { ascii: 'LinkFont' })] },
      {
        type: 'inlineSdt',
        content: [{ type: 'insertion', content: [styledRun('c', { ascii: 'TrackedFont' })] }],
      },
      { type: 'insertion', content: [styledRun('d', { ascii: 'UntrackedFont' })] },
      {
        type: 'simpleField',
        content: [styledRun('e', { ascii: 'FieldFont' })],
        fieldResult: [styledRun('f', { ascii: 'ResultFont' })],
      },
      {
        type: 'complexField',
        fieldCode: [styledRun('g', { ascii: 'CodeFont' })],
        fieldResult: [styledRun('h', { ascii: 'ComplexResultFont' })],
      },
      styledRun('i', { ascii: '' }),
      { type: 'run', content: [{ type: 'text', text: 'plain' }] },
    ],
  },
  {
    type: 'table',
    rows: [{ cells: [{ content: [{ type: 'paragraph', content: [styledRun('t', { ascii: 'TableFont' })] }] }] }],
  },
  { type: 'sectionBreak' },
];
const theme = {
  fontScheme: {
    majorFont: { latin: 'Calibri Light', ea: '新細明體', fonts: { Jpan: 'ＭＳ 明朝', Hang: '맑은 고딕', Empty: '' } },
    minorFont: { latin: 'Calibri', cs: 'Traditional Arabic' },
  },
};
const styles = {
  docDefaults: {
    rPr: { fontFamily: { ascii: 'DefaultFont' } },
    pPr: { runProperties: { fontFamily: { hAnsi: 'DefaultParaFont' } } },
  },
  styles: [
    { rPr: { fontFamily: { ascii: 'StyleFont' } } },
    { pPr: { runProperties: { fontFamily: { eastAsia: 'StyleEaFont' } } } },
    {},
  ],
};
const docs: unknown[] = [
  {
    package: {
      theme, styles,
      document: { content: bodyBlocks },
      headers: { h1: { content: [{ type: 'paragraph', content: [styledRun('h', { ascii: 'HeaderFont' })] }] } },
      footers: { f1: { content: [{ type: 'paragraph', content: [styledRun('f', { ascii: 'FooterFont' })] }] } },
      footnotes: [{ content: [{ type: 'paragraph', content: [styledRun('n', { ascii: 'FootnoteFont' })] }] }],
      endnotes: [{ content: [{ type: 'table', rows: [{ cells: [{ content: [{ type: 'paragraph', content: [styledRun('e', { ascii: 'EndnoteFont' })] }] }] }] }] }],
    },
  },
  { package: {} },
  { package: { document: { content: [] } } },
  {
    package: {
      theme: {},
      styles: { styles: [] },
      document: { content: bodyBlocks.slice(1) },
      footnotes: [],
    },
  },
];
function withMaps(doc: unknown) {
  const clone = structuredClone(doc) as { package: Record<string, unknown> };
  for (const key of ['headers', 'footers']) {
    const value = clone.package[key] as Record<string, unknown> | undefined;
    if (value) clone.package[key] = new Map(Object.entries(value));
  }
  return clone;
}
const extract = docs.map((doc) => ({ doc, out: extractor.extractFonts(withMaps(doc) as never) }));
const summary = docs.map((doc) => ({ doc, out: extractor.getFontSummary(withMaps(doc) as never) }));
const packages: unknown[] = [
  {
    theme, styles,
    fontTable: { fonts: [{ name: 'EmbeddedFont' }, { name: '' }, {}] },
    document: { content: bodyBlocks },
  },
  {},
  { fontTable: { fonts: [{ name: 'OnlyFont' }] } },
];
const extractPackage = packages.map((pkg) => ({
  pkg, out: extractor.extractFontsFromPackage(pkg as never),
}));

const golden = {
  findAll, replaceAll, replaceFirst, patterns, misc, findParagraph, findDocument,
  resolveFamily, hasGoogle, googleEquiv, substitute, googleLoad, buildString, themeFont,
  extract, summary, extractPackage,
};
const out = new URL('./find-font-golden.json', import.meta.url);
await Bun.write(out, JSON.stringify(golden));
const counts = Object.entries(golden).map(([k, v]) => `${k}=${Array.isArray(v) ? v.length : 'obj'}`);
console.log(counts.join(' '));
