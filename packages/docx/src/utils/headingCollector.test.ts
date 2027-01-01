import { beforeAll, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { preloadPureUtilsWasm } from '../wasm/pureUtils';
import { engineKind } from '../wasm/engineParse';
import type { EditorTreeNode } from '../types/editorTree';
import { collectHeadings } from './headingCollector';

function node(name: string, attrs: Record<string, unknown>, children: EditorTreeNode[] = [], text?: string) {
  return {
    type: { name, create: () => undefined as never },
    attrs,
    marks: [],
    nodeSize: 1,
    content: { size: children.length },
    isText: name === 'text',
    isTextblock: name === 'paragraph',
    isInline: name === 'text',
    text,
    forEach: (callback: (child: EditorTreeNode, offset: number, index: number) => void) =>
      children.forEach((child, index) => callback(child, index, index)),
    descendants: (callback: (child: EditorTreeNode, pos: number) => boolean | void) =>
      children.forEach((child, index) => callback(child, index * 10)),
  } as EditorTreeNode;
}

const paragraph = (attrs: Record<string, unknown>, text: string) =>
  node('paragraph', attrs, [node('text', {}, [], text)]);

beforeAll(async () => {
  if (engineKind !== 'native') {
    await preloadPureUtilsWasm(
      new Uint8Array(readFileSync(resolve(import.meta.dir, '../wasm/generated/parse/docx_parse_bg.wasm')))
    );
  }
});

test('the legacy collector reads outline levels and HeadingN style ids', () => {
  const doc = node('doc', {}, [
    paragraph({ outlineLevel: 1 }, 'Direct'),
    paragraph({ styleId: 'Heading2' }, 'Built-in'),
    paragraph({ outlineLevel: 9, styleId: 'Heading1' }, 'Body level'),
    paragraph({ styleId: 'Title' }, 'Plain'),
    paragraph({ outlineLevel: 0 }, '   '),
  ]);
  expect(collectHeadings(doc)).toEqual([
    { text: 'Direct', level: 1, pmPos: 0 },
    { text: 'Built-in', level: 1, pmPos: 10 },
  ]);
});
