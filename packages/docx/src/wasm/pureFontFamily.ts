/**
 * Resident WASM facade for the Rust font-family merge (`font_family.rs`,
 * D7 follow-up). JSON marshalling; `undefined` fields stay absent.
 */

import { pureUtilsGlue } from './pureUtils';
import type { TextFormatting } from '../types/document';

type FontFamily = NonNullable<TextFormatting['fontFamily']>;

type FontFamilyExports = {
  pure_merge_font_family(targetJson: string, sourceJson: string): string;
};

let capabilityChecked = false;

function fontGlue(): FontFamilyExports {
  const glue = pureUtilsGlue() as unknown as FontFamilyExports;
  if (!capabilityChecked) {
    if (typeof glue.pure_merge_font_family !== 'function') {
      throw new Error(
        'Font-family wasm exports are missing (pure_merge_font_family); the wasm asset and JS ' +
          'glue appear to come from different versions — align the package version or refresh ' +
          'the asset cache'
      );
    }
    capabilityChecked = true;
  }
  return glue;
}

/**
 * Merge two `<w:rFonts>` references per ECMA-376 §17.3.2.27: when the
 * source touches either side of an explicit/theme pair, both sides are
 * replaced from the source so a stale theme reference cannot leak
 * through and override an explicit name.
 */
export function mergeFontFamily(target: FontFamily | undefined, source: FontFamily): FontFamily {
  return JSON.parse(
    fontGlue().pure_merge_font_family(
      JSON.stringify(target ?? null),
      JSON.stringify(source ?? null)
    )
  ) as FontFamily;
}
