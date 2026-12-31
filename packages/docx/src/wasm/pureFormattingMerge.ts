/**
 * Resident WASM facade for the Rust formatting merge
 * (`formatting_merge.rs`, D7 follow-up). Open records cross as JSON so
 * absent vs `null` fields keep their distinction; result key order is
 * not preserved. Browser sync calls need `preloadPureUtilsWasm()` first
 * (hard fail, no TS fallback); Node/Bun disk-init via `ensure()`.
 */

import { pureUtilsGlue } from './pureUtils';
import type { ParagraphFormatting, TextFormatting } from '../types/document';

type FormattingMergeExports = {
  pure_merge_text_formatting(targetJson: string, sourceJson: string): string | undefined | null;
  pure_merge_style_run_formatting(targetJson: string, sourceJson: string): string | undefined | null;
  pure_merge_paragraph_formatting(targetJson: string, sourceJson: string): string | undefined | null;
};

let capabilityChecked = false;

function formattingGlue(): FormattingMergeExports {
  const glue = pureUtilsGlue() as unknown as FormattingMergeExports;
  if (!capabilityChecked) {
    if (typeof glue.pure_merge_text_formatting !== 'function') {
      throw new Error(
        'Formatting merge wasm exports are missing (pure_merge_text_formatting); the wasm ' +
          'asset and JS glue appear to come from different versions — align the package ' +
          'version or refresh the asset cache'
      );
    }
    capabilityChecked = true;
  }
  return glue;
}

const json = (value: unknown): string => JSON.stringify(value ?? null);

/**
 * Merge two `TextFormatting` objects (source overrides target) per
 * ECMA-376 §17.3.2: `fontFamily` merges per slot pair, `color` with
 * `auto` and no explicit color/theme does not override, other
 * object-shaped fields shallow-merge, primitives replace.
 */
export function mergeTextFormatting(
  target: TextFormatting | undefined,
  source: TextFormatting | undefined
): TextFormatting | undefined {
  const result = formattingGlue().pure_merge_text_formatting(json(target), json(source));
  return result == null ? undefined : (JSON.parse(result) as TextFormatting);
}

/**
 * `mergeTextFormatting`, then boolean toggle fields present in `source`
 * become `!!target[key] !== source[key]` (style on/off properties
 * toggle against the inherited value).
 */
export function mergeStyleRunFormatting(
  target: TextFormatting | undefined,
  source: TextFormatting | undefined
): TextFormatting | undefined {
  const result = formattingGlue().pure_merge_style_run_formatting(json(target), json(source));
  return result == null ? undefined : (JSON.parse(result) as TextFormatting);
}

/**
 * Merge two `ParagraphFormatting` objects: `runProperties` merges via
 * `mergeTextFormatting`, `borders`/`numPr`/`frame` shallow-merge,
 * `tabs` arrays are copied, everything else replaces.
 */
export function mergeParagraphFormatting(
  target: ParagraphFormatting | undefined,
  source: ParagraphFormatting | undefined
): ParagraphFormatting | undefined {
  const result = formattingGlue().pure_merge_paragraph_formatting(json(target), json(source));
  return result == null ? undefined : (JSON.parse(result) as ParagraphFormatting);
}
