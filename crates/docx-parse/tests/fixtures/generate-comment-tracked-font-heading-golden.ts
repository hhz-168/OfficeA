// Regenerates comment-tracked-font-heading-golden.json from the TS originals:
//   bun crates/docx-parse/tests/fixtures/generate-comment-tracked-font-heading-golden.ts
// Numbers that may be NaN/Infinity/-0 are f64 bit patterns (hex).
import {
  createCommentIdAllocator,
  PENDING_COMMENT_ID,
} from '../../../../packages/docx/src/utils/commentIdAllocator';
import { createComment } from '../../../../packages/docx/src/utils/commentFactory';
import {
  hasTrackedControlContent,
  visitTrackedControlContent,
} from '../../../../packages/docx/src/utils/trackedControlContent';
import {
  deobfuscateFont,
  isValidFontKey,
} from '../../../../packages/docx/src/utils/fontDeobfuscation';
import { collectHeadings } from '../../../../packages/docx/src/utils/headingCollector';

const view = new DataView(new ArrayBuffer(8));
const bits = (n: number) => {
  view.setFloat64(0, n);
  return view.getBigUint64(0).toString(16).padStart(16, '0');
};

let state = 0x44_4;
const rand = () => {
  state = (state + 0x6d2b79f5) | 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const pick = <T,>(xs: readonly T[]): T => xs[Math.floor(rand() * xs.length)];
const int = (lo: number, hi: number) => lo + Math.floor(rand() * (hi - lo + 1));

// --- commentIdAllocator ----------------------------------------------------
// Ops: ["next"] | ["seed", bits]. Expected: every next() result, in order.
const seedPool = [
  0, 1, 2, 5, -1, -100, 0.5, 1.5, 2.9, NaN, Infinity, -Infinity, -0,
  1e15, 9007199254740991, 1e308,
];
const allocatorCases: unknown[] = [];
const allocatorScripts: (readonly (readonly [string, number?])[])[] = [
  [['next'], ['next'], ['next']],
  [['seed', 0], ['next']],
  [['seed', 1], ['next'], ['next']],
  [['seed', 10], ['next'], ['seed', 5], ['next'], ['seed', 11], ['next']],
  [['seed', -5], ['next']],
  [['next'], ['seed', 1], ['next']],
];
for (let i = 0; i < 40; i++) {
  const ops: [string, number?][] = [];
  for (let j = 0; j < int(1, 8); j++) {
    if (rand() < 0.5) ops.push(['next']);
    else ops.push(['seed', pick(seedPool)]);
  }
  allocatorScripts.push(ops);
}
for (const ops of allocatorScripts) {
  const allocator = createCommentIdAllocator();
  const results: string[] = [];
  for (const [op, arg] of ops) {
    if (op === 'next') results.push(bits(allocator.next()));
    else allocator.seedAbove(arg as number);
  }
  allocatorCases.push({
    ops: ops.map(([op, arg]) => (op === 'next' ? ['next'] : ['seed', bits(arg as number)])),
    results,
  });
}

// --- commentFactory ----------------------------------------------------------
// Date is faked per case so the ISO string is deterministic.
const RealDate = Date;
const commentCases: unknown[] = [];
const epochPool = [
  0, 1, -1, 999, 1000, 1700000000123, -62135596800000, // year 0001
  -62167219200000, // year 0000
  253402300799999, // 9999-12-31T23:59:59.999Z
  253402300800000, // year 10000 (expanded)
  -377705116800000, // year -10000-ish (expanded, negative)
  8640000000000000, -8640000000000000, // Date range ends
  123456789.9, -123456789.9, // fractional ms truncates toward zero
];
const parentPool: (number | undefined)[] = [undefined, 0, 1, -1, 42, 1.5, NaN, Infinity];
for (let i = 0; i < 64; i++) {
  const epochMs = i < epochPool.length ? epochPool[i] : int(-2e12, 2e12);
  const parentId = pick(parentPool);
  const seed = pick([0, 0, 7, 100]);
  const text = pick(['hello', '', '中文註解', 'a\nb', '🎉 emoji', '  spaces  ']);
  const author = pick(['finn', '', 'pan peter', '作者']);
  class FakeDate extends RealDate {
    constructor() {
      super(epochMs);
    }
  }
  globalThis.Date = FakeDate as DateConstructor;
  const allocator = createCommentIdAllocator();
  if (seed) allocator.seedAbove(seed);
  const comment = createComment(allocator, text, author, parentId);
  globalThis.Date = RealDate;
  commentCases.push({
    epochMs: bits(epochMs),
    seed,
    text,
    author,
    parentId: parentId === undefined ? null : bits(parentId),
    expected: {
      id: bits(comment.id),
      author: comment.author,
      date: comment.date,
      hasParent: 'parentId' in comment,
      parentId: comment.parentId === undefined ? null : bits(comment.parentId),
      content: comment.content,
    },
  });
}

// --- trackedControlContent ---------------------------------------------------
let nodeSeq = 0;
type Node = Record<string, unknown>;
const leafTypes = ['run', 'bookmarkStart', 'commentRangeStart', 'break', 'tab'];
function randomTree(depth: number): Node {
  const id = nodeSeq++;
  const type =
    depth <= 0
      ? pick(leafTypes)
      : pick([
          ...leafTypes,
          'inlineSdt', 'insertion', 'deletion', 'moveFrom', 'moveTo',
          'hyperlink', 'simpleField', 'complexField', 'paragraph', 'smartTag',
        ]);
  const node: Node = { type, __id: id };
  const kids = () =>
    Array.from({ length: int(0, 3) }, () => randomTree(depth - 1));
  if (['inlineSdt', 'insertion', 'deletion', 'moveFrom', 'moveTo'].includes(type)) {
    node.content = kids();
  } else if (type === 'hyperlink') {
    node.children = kids();
    const variant = pick(['absent', 'null', 'empty', 'kids']);
    if (variant === 'null') node.structuredChildren = null;
    else if (variant === 'empty') node.structuredChildren = [];
    else if (variant === 'kids') node.structuredChildren = kids();
  } else if (type === 'simpleField') {
    node.content = kids();
    const variant = pick(['absent', 'null', 'emptyObj', 'inlineNull', 'inlineEmpty', 'inlineKids']);
    if (variant === 'null') node.structuredResult = null;
    else if (variant === 'emptyObj') node.structuredResult = {};
    else if (variant === 'inlineNull') node.structuredResult = { inline: null };
    else if (variant === 'inlineEmpty') node.structuredResult = { inline: [] };
    else if (variant === 'inlineKids') node.structuredResult = { inline: kids() };
  } else if (type === 'complexField') {
    node.fieldCode = kids();
    node.fieldResult = kids();
    const codeVariant = pick(['absent', 'null', 'inlineNull', 'inlineKids']);
    if (codeVariant === 'null') node.structuredCode = null;
    else if (codeVariant === 'inlineNull') node.structuredCode = { inline: null };
    else if (codeVariant === 'inlineKids') node.structuredCode = { inline: kids() };
    const resultVariant = pick(['absent', 'null', 'inlineEmpty', 'inlineKids']);
    if (resultVariant === 'null') node.structuredResult = null;
    else if (resultVariant === 'inlineEmpty') node.structuredResult = { inline: [] };
    else if (resultVariant === 'inlineKids') node.structuredResult = { inline: kids() };
  } else if (type === 'paragraph' || type === 'smartTag') {
    node.content = kids(); // not traversed by the visitor
  }
  return node;
}
const trackedCases: unknown[] = [];
const run = (id: number): Node => ({ type: 'run', __id: id });
const wrap = (type: string, id: number, content: Node[]): Node => ({ type, __id: id, content });
// Hand cases: control/revision nesting in both orders, field code runs.
const handTrees: Node[] = [
  wrap('inlineSdt', 0, [wrap('insertion', 1, [run(2)])]),
  wrap('insertion', 0, [wrap('inlineSdt', 1, [run(2)])]),
  wrap('inlineSdt', 0, [run(1)]),
  wrap('deletion', 0, [run(1)]),
  run(0),
  wrap('inlineSdt', 0, [
    { type: 'complexField', __id: 1, fieldCode: [run(2)], fieldResult: [run(3)] },
  ]),
  wrap('moveTo', 0, [
    { type: 'hyperlink', __id: 1, children: [wrap('inlineSdt', 2, [run(3)])] },
  ]),
];
for (const tree of handTrees) {
  const visited: number[] = [];
  visitTrackedControlContent(tree as never, (n) => visited.push((n as Node).__id as number));
  trackedCases.push({ tree, visited, has: hasTrackedControlContent(tree as never) });
}
for (let i = 0; i < 120; i++) {
  nodeSeq = 0;
  const tree = randomTree(int(1, 4));
  const visited: number[] = [];
  visitTrackedControlContent(tree as never, (n) => visited.push((n as Node).__id as number));
  trackedCases.push({ tree, visited, has: hasTrackedControlContent(tree as never) });
}

// --- fontDeobfuscation -------------------------------------------------------
const keyPool: (string | null | undefined)[] = [
  '001B70DC-AA60-4AD5-90EC-18A0948E1EAE', // spec example
  '{001B70DC-AA60-4AD5-90EC-18A0948E1EAE}',
  '001b70dcaa604ad590ec18a0948e1eae',
  'FFFFFFFF-FFFF-FFFF-FFFF-FFFFFFFFFFFF',
  '00000000-0000-0000-0000-000000000000',
  '  001B70DC AA60 4AD5 90EC 18A0948E1EAE  ',
  'zz001B70DC-AA60-4AD5-90EC-18A0948E1EAEzz', // non-hex stripped, still 32
  '001B70DC-AA60-4AD5-90EC-18A0948E1EA', // 31 hex
  '001B70DC-AA60-4AD5-90EC-18A0948E1EAEE', // 33 hex
  'GGGGGGGG-GGGG-GGGG-GGGG-GGGGGGGGGGGG',
  '', 'not-a-guid', null, undefined,
];
for (let i = 0; i < 20; i++) {
  let hex = '';
  for (let j = 0; j < 32; j++) hex += '0123456789ABCDEF'[int(0, 15)];
  keyPool.push(
    `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`,
  );
}
const fontCases: unknown[] = [];
const toHex = (bytes: Uint8Array) =>
  [...bytes].map((b) => b.toString(16).padStart(2, '0')).join('');
for (const key of keyPool) {
  for (const len of [0, 1, 15, 16, 31, 32, 33, 64]) {
    const data = new Uint8Array(len);
    for (let i = 0; i < len; i++) data[i] = int(0, 255);
    let expected: string | null = null;
    let error: string | null = null;
    try {
      expected = toHex(new Uint8Array(deobfuscateFont(data.buffer, key as string)));
    } catch (e) {
      error = (e as Error).message;
    }
    fontCases.push({
      key: key ?? null,
      keyAbsent: key === undefined,
      data: toHex(data),
      valid: isValidFontKey(key),
      expected,
      error,
    });
  }
}

// --- headingCollector ----------------------------------------------------------
interface HNode {
  name: string;
  outlineLevel?: number | null;
  styleId?: string | null;
  isText?: boolean;
  text?: string | null;
  pos: number;
  children: HNode[];
}
function toEditorNode(n: HNode): unknown {
  return {
    type: { name: n.name, create: () => undefined },
    attrs: { outlineLevel: n.outlineLevel, styleId: n.styleId },
    marks: [],
    nodeSize: 1,
    content: { size: n.children.length },
    isText: n.isText ?? n.name === 'text',
    isTextblock: n.name === 'paragraph',
    isInline: n.name === 'text',
    text: n.text,
    forEach: (cb: (c: unknown, o: number, i: number) => void) =>
      n.children.forEach((c, i) => cb(toEditorNode(c), i, i)),
    descendants: (cb: (c: unknown, pos: number) => void) => {
      const walk = (node: HNode) => {
        for (const child of node.children) {
          cb(toEditorNode(child), child.pos);
          walk(child);
        }
      };
      walk(n);
    },
  };
}
let posSeq = 0;
const textNode = (text: string | null): HNode => ({
  name: 'text', text, pos: posSeq++ * 3, children: [],
});
const para = (
  attrs: { outlineLevel?: number | null; styleId?: string | null },
  children: HNode[],
): HNode => ({ name: 'paragraph', ...attrs, pos: posSeq++ * 3, children });
const levelPool: (number | null | undefined)[] = [
  undefined, null, -1, -0, 0, 1, 2, 8, 9, 1.5, 8.5, NaN, Infinity, -Infinity,
];
const stylePool: (string | null | undefined)[] = [
  undefined, null, '', 'Heading1', 'Heading2', 'Heading9', 'Heading0',
  'heading3', 'HEADING1', 'Heading10', 'Heading', ' Heading1', 'Heading1 ',
  'Title', 'Heading١', 'Heading１',
];
const textPool = [
  'Title', '  padded  ', '', '   ', '\t\n', '中文標題', '🎉 Party',
  ' nbsp ', '　全形空白　', 'a b', '﻿bom﻿',
];
const headingCases: unknown[] = [];
for (let i = 0; i < 90; i++) {
  posSeq = 0;
  const paras: HNode[] = [];
  for (let j = 0; j < int(1, 6); j++) {
    const children: HNode[] = [];
    for (let k = 0; k < int(0, 3); k++) {
      if (rand() < 0.2) {
        children.push({
          name: pick(['hardBreak', 'image', 'paragraph']),
          outlineLevel: pick(levelPool),
          styleId: pick(stylePool),
          text: pick(textPool),
          pos: posSeq++ * 3,
          children: [textNode(pick(textPool))],
        });
      } else {
        children.push(textNode(rand() < 0.1 ? null : pick(textPool)));
      }
    }
    paras.push(
      para({ outlineLevel: pick(levelPool), styleId: pick(stylePool) }, children),
    );
  }
  const doc: HNode = {
    name: 'doc',
    pos: 0,
    children:
      rand() < 0.3
        ? [{ name: 'blockquote', pos: posSeq++ * 3, children: paras }]
        : paras,
  };
  const expected = collectHeadings(toEditorNode(doc) as never).map((h) => ({
    text: h.text,
    level: bits(h.level),
    pmPos: bits(h.pmPos),
  }));
  // Serialize with explicit nulls; NaN outlineLevel travels as bits.
  const encode = (n: HNode): unknown => ({
    name: n.name,
    outlineLevel:
      n.outlineLevel === undefined || n.outlineLevel === null
        ? null
        : bits(n.outlineLevel),
    styleId: n.styleId ?? null,
    isText: n.isText ?? n.name === 'text',
    text: n.text ?? null,
    pos: bits(n.pos),
    children: n.children.map(encode),
  });
  headingCases.push({ doc: encode(doc), expected });
}

const golden = {
  pendingCommentId: bits(PENDING_COMMENT_ID),
  allocator: allocatorCases,
  commentFactory: commentCases,
  trackedControl: trackedCases,
  fontDeobfuscation: fontCases,
  headingCollector: headingCases,
};
const counts = Object.fromEntries(
  Object.entries(golden).map(([k, v]) => [k, Array.isArray(v) ? v.length : 1]),
);
console.log(counts, 'total', Object.values(counts).reduce((a, b) => a + b, 0));
await Bun.write(
  new URL('./comment-tracked-font-heading-golden.json', import.meta.url),
  JSON.stringify(golden),
);
