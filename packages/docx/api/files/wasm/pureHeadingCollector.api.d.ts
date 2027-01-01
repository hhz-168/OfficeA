// @betteroffice/docx declaration wasm/pureHeadingCollector.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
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
import type { EditorTreeNode } from '../types/editorTree';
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
export declare function collectHeadings(doc: EditorTreeNode): HeadingInfo[];
