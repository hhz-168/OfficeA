/**
 * Resident WASM facade for the Rust heading collector
 * (`heading_collector.rs`, D7 follow-up). The facade walks the
 * `EditorTreeNode` contract (`descendants` for positions, `forEach` for
 * children) and sends a plain tree; outlineLevel/pos cross as f64 bit
 * patterns so NaN/Infinity/-0 survive. Browser sync calls need
 * `preloadPureUtilsWasm()` first (hard fail, no TS fallback); Node/Bun
 * disk-init via `ensure()`.
 *
 * Divergences from the TS original: lone surrogates in text/styleId
 * cross as U+FFFD; a node object shared at several positions reports
 * the first position `descendants` gave it; paragraph attrs are read
 * for every paragraph up front rather than only when the walk reaches
 * it.
 */

import { pureUtilsGlue } from './pureUtils';
import type { EditorTreeNode } from '../types/editorTree';

type HeadingCollectorExports = {
  pure_collect_headings_json(treeJson: string): string;
};

let capabilityChecked = false;

function headingGlue(): HeadingCollectorExports {
  const glue = pureUtilsGlue() as unknown as HeadingCollectorExports;
  if (!capabilityChecked) {
    if (typeof glue.pure_collect_headings_json !== 'function') {
      throw new Error(
        'Heading collector wasm exports are missing (pure_collect_headings_json); the ' +
          'wasm asset and JS glue appear to come from different versions — align the ' +
          'package version or refresh the asset cache'
      );
    }
    capabilityChecked = true;
  }
  return glue;
}

/**
 * Information about a heading found in the document.
 * @public
 */
export interface HeadingInfo {
  /** The text content of the heading */
  text: string;
  /** Outline level (0 = Heading 1, 1 = Heading 2, etc.) */
  level: number;
  /** Document position of the paragraph node */
  pmPos: number;
}

const view = new DataView(new ArrayBuffer(8));
function bits(value: number): string {
  view.setFloat64(0, value);
  return view.getBigUint64(0).toString(16).padStart(16, '0');
}
function fromBits(hex: string): number {
  view.setBigUint64(0, BigInt(`0x${hex}`));
  return view.getFloat64(0);
}

type PlainNode = {
  name: string;
  outlineLevel: string | null;
  styleId: string | null;
  isText: boolean;
  text: string | null;
  pos: string;
  children: PlainNode[];
};

/**
 * Collect all headings from a document.
 *
 * Detection logic:
 * 1. Check `outlineLevel` attr (set by OOXML parsing or style resolution)
 * 2. Fallback to `styleId` matching /^[Hh]eading(\d)$/
 *
 * @deprecated A legacy tree walker kept for compatibility. `YrsSession.headings(story)` classifies
 * headings with the engine's resolver, which also reads style inheritance and document defaults.
 * @public
 */
export function collectHeadings(doc: EditorTreeNode): HeadingInfo[] {
  const positions = new Map<EditorTreeNode, number>();
  doc.descendants((node, pos) => {
    if (!positions.has(node)) positions.set(node, pos);
  });
  const plain = (node: EditorTreeNode): PlainNode => {
    const name = node.type.name;
    const children: PlainNode[] = [];
    node.forEach((child) => {
      children.push(plain(child));
    });
    const isParagraph = name === 'paragraph';
    const outlineLevel = isParagraph ? node.attrs.outlineLevel : undefined;
    const styleId = isParagraph ? (node.attrs.styleId as string | null) : null;
    return {
      name,
      outlineLevel:
        outlineLevel === undefined || outlineLevel === null ? null : bits(outlineLevel),
      styleId: styleId ?? null,
      isText: node.isText,
      text: node.text ?? null,
      pos: bits(positions.get(node) ?? 0),
      children,
    };
  };
  const root: PlainNode = {
    name: doc.type.name,
    outlineLevel: null,
    styleId: null,
    isText: doc.isText,
    text: doc.text ?? null,
    pos: bits(0),
    children: [],
  };
  doc.forEach((child) => {
    root.children.push(plain(child));
  });
  const json = headingGlue().pure_collect_headings_json(JSON.stringify(root));
  const headings = JSON.parse(json) as { text: string; level: string; pmPos: string }[];
  return headings.map((heading) => ({
    text: heading.text,
    level: fromBits(heading.level),
    pmPos: fromBits(heading.pmPos),
  }));
}
