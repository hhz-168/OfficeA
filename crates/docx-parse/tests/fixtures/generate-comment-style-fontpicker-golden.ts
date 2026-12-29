// Regenerates comment-style-fontpicker-golden.json from the TS originals:
//   bun crates/docx-parse/tests/fixtures/generate-comment-style-fontpicker-golden.ts
// documentPickerFonts imports fontExtractor/fontResolver/fontLoader, which
// need the fonts package built and a DOM probe; those three are stubbed
// with deterministic fakes so only the pure core is measured. The Rust
// port injects the same fakes. Numbers that may be NaN/Infinity/-0 are
// f64 bit patterns (hex); strings JS may slice into lone surrogates are
// UTF-16 code-unit arrays.
import { mock } from 'bun:test';

mock.module('../../../../packages/docx/src/utils/fontExtractor', () => ({
  extractFonts: () => [],
}));
mock.module('../../../../packages/docx/src/utils/fontResolver', () => ({
  resolveFontFamily: (name: string) => ({ cssFallback: `css:${name}` }),
}));
mock.module('../../../../packages/docx/src/utils/fontLoader', () => ({
  canRenderFont: () => false,
}));

const comments = await import('../../../../packages/docx/src/utils/comments');
const bodyText = await import('../../../../shared/office-session/commentBodyText');
const stylePreview = await import('../../../../packages/docx/src/utils/stylePreview');
const picker = await import('../../../../packages/docx/src/utils/documentPickerFonts');
const fontOptions = await import('../../../../packages/docx/src/utils/fontOptions');

const view = new DataView(new ArrayBuffer(8));
const bits = (n: number) => {
  view.setFloat64(0, n);
  return view.getBigUint64(0).toString(16).padStart(16, '0');
};
const units = (s: string) => Array.from({ length: s.length }, (_, i) => s.charCodeAt(i));

let state = 0x55_5;
const rand = () => {
  state = (state + 0x6d2b79f5) | 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const pick = <T,>(xs: readonly T[]): T => xs[Math.floor(rand() * xs.length)];
const int = (lo: number, hi: number) => lo + Math.floor(rand() * (hi - lo + 1));

// --- comment body text ------------------------------------------------------
const leafPool: unknown[] = [
  { type: 'text', text: 'hello' },
  { type: 'text', text: ' 世界 ' },
  { type: 'text' },
  { type: 'text', text: 42 },
  { type: 'tab' },
  { type: 'break' },
  { type: 'softHyphen' },
  { type: 'noBreakHyphen' },
  { type: 'symbol', char: '§' },
  { type: 'symbol' },
  { type: 'unknown', content: [{ type: 'text', text: 'hidden' }] },
  null,
  42,
  'raw string',
  true,
];
function randomNode(depth: number): unknown {
  if (depth <= 0 || rand() < 0.4) return pick(leafPool);
  const kids = () => Array.from({ length: int(0, 3) }, () => randomNode(depth - 1));
  switch (pick(['paragraph', 'run', 'inlineSdt', 'blockSdt', 'hyperlink', 'simpleField', 'complexField', 'table', 'tableRow', 'tableCell', 'array'] as const)) {
    case 'hyperlink':
      return rand() < 0.5
        ? { type: 'hyperlink', structuredChildren: kids(), children: kids() }
        : { type: 'hyperlink', children: kids() };
    case 'simpleField':
      return pick([
        { type: 'simpleField', structuredResult: { inline: kids() }, content: kids() },
        { type: 'simpleField', structuredResult: { blocks: kids() }, content: kids() },
        { type: 'simpleField', content: kids() },
        { type: 'simpleField', structuredResult: null, content: kids() },
      ]);
    case 'complexField':
      return pick([
        { type: 'complexField', structuredResult: { inline: kids() }, fieldResult: kids() },
        { type: 'complexField', fieldResult: kids() },
      ]);
    case 'table':
      return { type: 'table', rows: kids() };
    case 'tableRow':
      return rand() < 0.85
        ? { type: 'tableRow', cells: kids() }
        : { type: 'tableRow' };
    case 'array':
      return kids();
    default:
      return { type: pick(['paragraph', 'run', 'inlineSdt', 'blockSdt', 'tableCell']), content: kids() };
  }
}
const bodyCases: unknown[] = [null, undefined, 'plain', 'trailing\n', [], [{ type: 'paragraph', content: [{ type: 'text', text: 'a' }] }]];
for (let i = 0; i < 120; i++) bodyCases.push(randomNode(3));
const commentBody = bodyCases.map((body) => ({
  body: body === undefined ? null : body,
  absent: body === undefined,
  plain: bodyText.plainTextFromValue(body),
  commentBody: bodyText.commentBodyText(body),
  commentText: comments.getCommentText(body as never),
}));
const richCases: unknown[] = [];
for (let i = 0; i < 60; i++) {
  const content = randomNode(2);
  const blockContent = pick([undefined, [], [randomNode(2)], randomNode(2)]);
  richCases.push({
    content,
    blockContent: blockContent === undefined ? null : blockContent,
    blockAbsent: blockContent === undefined,
    expected: comments.getRichCommentText({ content, blockContent } as never),
  });
}

// --- initials / avatar / review / semantic id / truncate --------------------
const namePool = [
  '', ' ', 'finn', 'finn huckleberry', '  finn   huckleberry  ', 'pan peter',
  'ßeta gamma', 'émile zola', '李 小龍', '😀 smile', 'a', 'a b c d',
  'İbrahim tatlı', 'ﬀoo bar', 'x\ty\nz', ' nbsp name ', '﻿bom name',
  'ǳeněk novák', 'ﬀ', 'ß', 'ﬀ ß', 'Ａ Ｂ',
];
const charPool = ['a', 'B', 'ß', 'é', '李', '😀', 'ﬀ', 'i', 'İ', ' ', '\t', ' ', 'z', 'ǳ'];
for (let i = 0; i < 80; i++) {
  namePool.push(Array.from({ length: int(0, 12) }, () => pick(charPool)).join(''));
}
const initials = namePool.map((name) => ({ name, expected: units(comments.getInitials(name)) }));
const avatar = namePool.map((name) => ({ name, expected: comments.getAvatarColor(name) }));

const reviewCases: unknown[] = [];
for (const color of [undefined, '', '#123456', 'red']) {
  for (const paletteIndex of [undefined, 0, 1, 11, 12, 25, -1, -13, 1.5, NaN, Infinity, -Infinity, 1e15]) {
    for (const name of [undefined, '', 'finn']) {
      reviewCases.push({
        name: name ?? null,
        color: color ?? null,
        paletteIndex: paletteIndex === undefined ? null : bits(paletteIndex),
        expected: comments.getReviewColor({ name, color, paletteIndex }) ?? null,
      });
    }
  }
}

const semanticIds: unknown[] = [
  'abc', 'a b.c/d', '', 'ünïcödé', '😀x', '_-A9', 0, 1, -5, 1.5, 1e21, NaN, Infinity, -0,
];
const semantic = semanticIds.map((id) => ({
  id: typeof id === 'number' ? { num: bits(id) } : { str: id },
  expected: comments.getCommentSemanticId(id as never),
}));

const truncateCases: unknown[] = [];
const maxPool = [undefined, 0, 1, 2, 5, 50, -1, -100, 2.9, NaN, Infinity, -Infinity];
for (const text of [...namePool.slice(0, 20), 'x'.repeat(60), '😀'.repeat(30), 'a😀b'.repeat(20)]) {
  for (const maxLength of maxPool) {
    truncateCases.push({
      text,
      maxLength: maxLength === undefined ? null : bits(maxLength),
      expected: units(comments.truncateText(text, maxLength)),
    });
  }
}

// --- style preview ------------------------------------------------------------
const styleIds = ['Title', 'Subtitle', 'Heading1', 'Heading2', 'Heading3', 'Heading4', 'Heading5', 'Heading6', 'Normal', 'Heading', 'Heading10', 'Quote', 'title', ''];
const previewCases: unknown[] = [];
for (const styleId of styleIds) {
  for (const fontSize of [undefined, 0, 16, 22, 24, 100, 21, NaN, -10, Infinity]) {
    for (const bold of [undefined, true, false]) {
      for (const italic of [undefined, true, false]) {
        for (const color of [undefined, '', 'FF0000', 'auto']) {
          if (rand() < 0.75) continue;
          previewCases.push({
            input: {
              styleId,
              fontSize: fontSize === undefined ? null : bits(fontSize),
              bold: bold ?? null,
              italic: italic ?? null,
              color: color ?? null,
            },
            expected: stylePreview.getStylePreviewProps({ styleId, fontSize, bold, italic, color }),
          });
        }
      }
    }
  }
}

function randomStyle(): Record<string, unknown> {
  return {
    styleId: pick(styleIds),
    name: pick([undefined, '', 'My Style', '標題']),
    type: pick(['paragraph', 'character', 'table', undefined]),
    qFormat: pick([undefined, true, false]),
    hidden: pick([undefined, true, false]),
    semiHidden: pick([undefined, true, false]),
    uiPriority: pick([undefined, 0, 1, 9, 99, -1, 1.5, NaN]),
    rPr: pick([
      undefined,
      {},
      { fontSize: pick([undefined, 24, 0, NaN]), bold: pick([undefined, true, false]), italic: pick([undefined, true, false]), color: pick([undefined, {}, { rgb: 'FF0000' }, { rgb: '' }]) },
    ]),
  };
}
const resolveCases: unknown[] = [
  { styles: null, absent: true, expected: stylePreview.resolveParagraphStyleOptions(undefined) },
  { styles: [], absent: false, expected: stylePreview.resolveParagraphStyleOptions([]) },
];
for (let i = 0; i < 80; i++) {
  const styles = Array.from({ length: int(0, 8) }, randomStyle);
  const expected = stylePreview.resolveParagraphStyleOptions(styles as never).map((o) => ({
    styleId: o.styleId,
    name: o.name,
    priority: bits(o.priority),
    fontSize: o.fontSize === undefined ? null : bits(o.fontSize),
    bold: o.bold ?? null,
    italic: o.italic ?? null,
    color: o.color ?? null,
  }));
  // NaN cannot ride in JSON inputs; encode uiPriority/fontSize as bits.
  const encoded = styles.map((s) => {
    const rPr = s.rPr as Record<string, unknown> | undefined;
    return {
      ...s,
      name: s.name ?? null,
      type: s.type ?? null,
      qFormat: s.qFormat ?? null,
      hidden: s.hidden ?? null,
      semiHidden: s.semiHidden ?? null,
      uiPriority: s.uiPriority === undefined ? null : bits(s.uiPriority as number),
      rPr: rPr === undefined ? null : {
        fontSize: rPr.fontSize === undefined ? null : bits(rPr.fontSize as number),
        bold: rPr.bold ?? null,
        italic: rPr.italic ?? null,
        colorRgb: (rPr.color as { rgb?: string } | undefined)?.rgb ?? null,
      },
    };
  });
  resolveCases.push({ styles: encoded, absent: false, expected });
}

// --- font picker ---------------------------------------------------------------
const fontNamePool = ['Arial', 'arial', ' Arial ', 'Times New Roman', 'serif', 'Serif', 'sans-serif', 'monospace', 'cursive', 'fantasy', 'system-ui', '', '  ', '微軟正黑體', 'Calibri', 'İSTANBUL', 'ßeta'];
const selectCases: unknown[] = [];
for (let i = 0; i < 80; i++) {
  const names = Array.from({ length: int(0, 8) }, () => pick(fontNamePool));
  const embedded = Array.from({ length: int(0, 3) }, () => pick(fontNamePool));
  const exclude = Array.from({ length: int(0, 3) }, () => pick(fontNamePool));
  const renderable = Array.from({ length: int(0, 4) }, () => pick(fontNamePool).trim());
  selectCases.push({
    names,
    embedded,
    exclude,
    renderable,
    expected: picker.selectRenderableFonts(names, {
      embeddedFamilies: new Set(embedded),
      exclude,
      canRender: (name: string) => renderable.includes(name),
    }),
  });
}

const excludeCases: unknown[] = [
  { fonts: null, absent: true, existing: ['Arial'], expected: picker.excludeFontsByName(undefined, ['Arial']) },
  { fonts: [], absent: false, existing: [], expected: picker.excludeFontsByName([], []) },
];
for (let i = 0; i < 60; i++) {
  const fonts = Array.from({ length: int(0, 6) }, () => ({
    name: pick(fontNamePool),
    fontFamily: pick(['x', 'y']),
    ...(rand() < 0.5 ? { category: pick(['serif', 'other']) } : {}),
  }));
  const existing = Array.from({ length: int(0, 3) }, () => pick(fontNamePool));
  excludeCases.push({ fonts, absent: false, existing, expected: picker.excludeFontsByName(fonts as never, existing) });
}

const normalizeCases: unknown[] = [];
const normalizeInputs: unknown[] = [
  undefined,
  [],
  ['Arial'],
  ['Arial', 'Arial'],
  ['Arial', { name: 'Arial', fontFamily: 'Arial' }, 'Arial', 'Calibri', 'Calibri'],
  [{ name: 'X', fontFamily: 'X', category: 'serif', extra: 1 }],
  [{ fontFamily: 'NoName' }, { fontFamily: 'AlsoNoName' }, { name: 'undefined', fontFamily: 'U' }, { name: 'undefined', fontFamily: 'U2' }],
  ['a', 'b', 'a', 'b', 'a'],
];
for (let i = 0; i < 40; i++) {
  normalizeInputs.push(
    Array.from({ length: int(0, 6) }, () =>
      rand() < 0.5 ? pick(fontNamePool) : { name: pick(fontNamePool), fontFamily: 'f' },
    ),
  );
}
for (const input of normalizeInputs) {
  for (const dev of [true, false]) {
    process.env.NODE_ENV = dev ? 'development' : 'production';
    const warnings: string[] = [];
    const originalWarn = console.warn;
    console.warn = (...args: unknown[]) => warnings.push(args.join(' '));
    const expected = fontOptions.normalizeFontFamilies(input as never);
    console.warn = originalWarn;
    normalizeCases.push({
      input: input === undefined ? null : input,
      absent: input === undefined,
      dev,
      expected: expected === undefined ? null : expected,
      warnings,
    });
  }
}

const golden = {
  commentBody,
  rich: richCases,
  initials,
  avatar,
  review: reviewCases,
  semantic,
  truncate: truncateCases,
  stylePreview: previewCases,
  resolveStyles: resolveCases,
  selectFonts: selectCases,
  excludeFonts: excludeCases,
  normalizeFonts: normalizeCases,
};
const out = new URL('./comment-style-fontpicker-golden.json', import.meta.url);
await Bun.write(out, JSON.stringify(golden));
const counts = Object.entries(golden).map(([k, v]) => `${k}=${(v as unknown[]).length}`).join(' ');
console.log(counts);
