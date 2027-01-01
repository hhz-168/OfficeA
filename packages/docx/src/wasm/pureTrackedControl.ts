/**
 * Resident WASM facade for the Rust tracked-control visitor
 * (`tracked_control.rs`, D7 follow-up). The paragraph-content tree
 * crosses as JSON with each object stamped by identity index, so the
 * callback receives the caller's original node objects in visit order,
 * duplicates included. Browser sync calls need `preloadPureUtilsWasm()`
 * first (hard fail, no TS fallback); Node/Bun disk-init via `ensure()`.
 *
 * Divergences from the TS original: non-array child fields are treated
 * as childless where JS would throw iterating them; the visited set is
 * computed before any callback runs, so a callback mutating the tree
 * mid-visit does not affect traversal (a throwing callback still stops
 * the remaining callbacks); cyclic or BigInt-bearing trees throw in
 * `JSON.stringify` instead of recursing.
 */

import { pureUtilsGlue } from './pureUtils';
import type { ParagraphContent } from '../types/document';

type TrackedControlExports = {
  pure_visit_tracked_control_content(
    treeJson: string,
    control: boolean,
    revision: boolean
  ): Float64Array;
  pure_has_tracked_control_content(treeJson: string): boolean;
};

let capabilityChecked = false;

function trackedGlue(): TrackedControlExports {
  const glue = pureUtilsGlue() as unknown as TrackedControlExports;
  if (!capabilityChecked) {
    if (typeof glue.pure_visit_tracked_control_content !== 'function') {
      throw new Error(
        'Tracked-control wasm exports are missing (pure_visit_tracked_control_content); ' +
          'the wasm asset and JS glue appear to come from different versions — align ' +
          'the package version or refresh the asset cache'
      );
    }
    capabilityChecked = true;
  }
  return glue;
}

function serializeTree(node: ParagraphContent): { json: string; objects: object[] } {
  const objects: object[] = [];
  const json = JSON.stringify(node, (_key, value: unknown) => {
    if (value !== null && typeof value === 'object' && !Array.isArray(value)) {
      let index = objects.indexOf(value);
      if (index < 0) {
        index = objects.length;
        objects.push(value);
      }
      return { ...(value as Record<string, unknown>), __visitIndex: index };
    }
    return value;
  });
  return { json, objects };
}

/**
 * Visit every node that is inside both a content control (`inlineSdt`)
 * and a tracked change (insertion/deletion/move), descending through
 * hyperlinks and fields (`structuredChildren`/`structuredResult.inline`
 * win over the fallback children when present and non-null, even when
 * empty; complex-field code is visited before its result). Runs are
 * only entered once both flags hold.
 */
export function visitTrackedControlContent(
  node: ParagraphContent,
  visit: (node: ParagraphContent) => void,
  control = false,
  revision = false
): void {
  const { json, objects } = serializeTree(node);
  const indices = trackedGlue().pure_visit_tracked_control_content(
    json,
    Boolean(control),
    Boolean(revision)
  );
  for (const index of indices) {
    visit(objects[index] as ParagraphContent);
  }
}

/** Whether the tree contains any tracked content-control content. */
export function hasTrackedControlContent(node: ParagraphContent): boolean {
  const { json } = serializeTree(node);
  return trackedGlue().pure_has_tracked_control_content(json);
}
