import { beforeAll, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { createComment, createCommentIdAllocator, PENDING_COMMENT_ID } from './pureComment';
import { hasTrackedControlContent, visitTrackedControlContent } from './pureTrackedControl';
import { deobfuscateFont, isValidFontKey } from './pureFontDeobfuscation';
import { collectHeadings } from './pureHeadingCollector';
import { preloadPureUtilsWasm } from './pureUtils';
import { engineKind } from './engineParse';
import type { EditorTreeNode } from '../types/editorTree';

// Boundary parity: the frozen batch-4 golden (generated from the TS
// originals, now shims/deleted) replayed through the real wasm
// boundary. Run with `bun test --isolate` like the other wasm routing
// tests. The golden must not be regenerated from Rust/facade output.
type Golden = {
  pendingCommentId: string;
  allocator: { ops: [string, string?][]; results: string[] }[];
  commentFactory: {
    epochMs: string;
    seed: number;
    text: string;
    author: string;
    parentId: string | null;
    expected: {
      id: string;
      author: string;
      date: string;
      hasParent: boolean;
      parentId: string | null;
      content: unknown;
    };
  }[];
  trackedControl: { tree: never; visited: number[]; has: boolean }[];
  fontDeobfuscation: {
    key: string | null;
    keyAbsent: boolean;
    data: string;
    valid: boolean;
    expected: string | null;
    error: string | null;
  }[];
  headingCollector: { doc: EncodedNode; expected: { text: string; level: string; pmPos: string }[] }[];
};
type EncodedNode = {
  name: string;
  outlineLevel: string | null;
  styleId: string | null;
  isText: boolean;
  text: string | null;
  pos: string;
  children: EncodedNode[];
};

const golden = JSON.parse(
  readFileSync(
    resolve(
      import.meta.dir,
      '../../../../crates/docx-parse/tests/fixtures/comment-tracked-font-heading-golden.json'
    ),
    'utf8'
  )
) as Golden;

const view = new DataView(new ArrayBuffer(8));
const bits = (value: number): string => {
  view.setFloat64(0, value);
  return view.getBigUint64(0).toString(16).padStart(16, '0');
};
const fromBits = (hex: string): number => {
  view.setBigUint64(0, BigInt(`0x${hex}`));
  return view.getFloat64(0);
};
const expectBits = (actual: number, expectedHex: string) => {
  if (Number.isNaN(fromBits(expectedHex))) expect(Number.isNaN(actual)).toBe(true);
  else expect(bits(actual)).toBe(expectedHex);
};

beforeAll(async () => {
  if (engineKind !== 'native') {
    await preloadPureUtilsWasm(
      new Uint8Array(readFileSync(resolve(import.meta.dir, 'generated/parse/docx_parse_bg.wasm')))
    );
  }
});

test('comment allocator and factory match the frozen golden through the wasm boundary', () => {
  expectBits(PENDING_COMMENT_ID, golden.pendingCommentId);
  let checked = 1;
  for (const c of golden.allocator) {
    const allocator = createCommentIdAllocator();
    const results: number[] = [];
    for (const [op, arg] of c.ops) {
      if (op === 'next') results.push(allocator.next());
      else allocator.seedAbove(fromBits(arg as string));
    }
    expect(results.length).toBe(c.results.length);
    results.forEach((result, i) => expectBits(result, c.results[i]));
    checked++;
  }
  const realNow = Date.now;
  try {
    for (const c of golden.commentFactory) {
      Date.now = () => fromBits(c.epochMs);
      const allocator = createCommentIdAllocator();
      if (c.seed) allocator.seedAbove(c.seed);
      const comment = createComment(
        allocator,
        c.text,
        c.author,
        c.parentId === null ? undefined : fromBits(c.parentId)
      );
      expectBits(comment.id, c.expected.id);
      expect(comment.author).toBe(c.expected.author);
      expect(comment.date).toBe(c.expected.date);
      expect('parentId' in comment).toBe(c.expected.hasParent);
      if (c.expected.hasParent) expectBits(comment.parentId as number, c.expected.parentId as string);
      expect(comment.content).toEqual(c.expected.content as never);
      checked++;
    }
  } finally {
    Date.now = realNow;
  }
  expect(checked).toBe(111);
});

test('tracked control visitor matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.trackedControl) {
    const visited: number[] = [];
    visitTrackedControlContent(c.tree, (node) => {
      visited.push((node as unknown as { __id: number }).__id);
    });
    expect(visited).toEqual(c.visited);
    expect(hasTrackedControlContent(c.tree)).toBe(c.has);
    checked++;
  }
  expect(checked).toBe(127);
});

const fromHex = (hex: string): Uint8Array => {
  const bytes = new Uint8Array(hex.length / 2);
  for (let i = 0; i < bytes.length; i++) bytes[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  return bytes;
};
const toHex = (bytes: Uint8Array): string =>
  [...bytes].map((byte) => byte.toString(16).padStart(2, '0')).join('');

test('font de-obfuscation matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.fontDeobfuscation) {
    expect(isValidFontKey(c.keyAbsent ? undefined : c.key)).toBe(c.valid);
    const data = fromHex(c.data);
    if (c.key === null) {
      // Out of type: the TS original threw a TypeError reading
      // `fontKey.replace` (engine-specific message); the facade throws.
      expect(() => deobfuscateFont(data.buffer as ArrayBuffer, c.key as never)).toThrow();
    } else if (c.error !== null) {
      expect(() => deobfuscateFont(data.buffer as ArrayBuffer, c.key as string)).toThrow(
        c.error
      );
    } else {
      const out = new Uint8Array(deobfuscateFont(data.buffer as ArrayBuffer, c.key));
      expect(toHex(out)).toBe(c.expected as string);
      expect(toHex(data)).toBe(c.data); // input not mutated
    }
    checked++;
  }
  expect(checked).toBe(272);
});

function toEditorNode(encoded: EncodedNode): EditorTreeNode {
  const pairs = encoded.children.map((child) => ({ encoded: child, node: toEditorNode(child) }));
  const children = pairs.map((pair) => pair.node);
  return {
    type: { name: encoded.name, create: () => undefined as never },
    attrs: {
      outlineLevel: encoded.outlineLevel === null ? null : fromBits(encoded.outlineLevel),
      styleId: encoded.styleId,
    },
    marks: [],
    nodeSize: 1,
    content: { size: children.length },
    isText: encoded.isText,
    isTextblock: encoded.name === 'paragraph',
    isInline: encoded.isText,
    text: encoded.text,
    forEach: (callback) => children.forEach((child, index) => callback(child, index, index)),
    descendants: (callback) => {
      const walk = (nodes: { encoded: EncodedNode; node: EditorTreeNode }[]) => {
        for (const { encoded: childEncoded, node } of nodes) {
          callback(node, fromBits(childEncoded.pos));
          node.descendants(callback);
        }
      };
      walk(pairs);
    },
  } as EditorTreeNode;
}

test('heading collector matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.headingCollector) {
    const headings = collectHeadings(toEditorNode(c.doc));
    expect(headings.length).toBe(c.expected.length);
    headings.forEach((heading, i) => {
      expect(heading.text).toBe(c.expected[i].text);
      expectBits(heading.level, c.expected[i].level);
      expectBits(heading.pmPos, c.expected[i].pmPos);
    });
    checked++;
  }
  expect(checked).toBe(90);
});
