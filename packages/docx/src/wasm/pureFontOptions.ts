/**
 * Resident WASM facade for the Rust font-option normaliser
 * (`font_picker.rs`, D7 follow-up). Browser sync calls need
 * `preloadPureUtilsWasm()` first (hard fail, no TS fallback); Node/Bun
 * disk-init via `ensure()`. Font objects never cross JSON: Rust returns
 * an expand/keep plan plus dev warning strings, so kept objects retain
 * identity. The `process.env.NODE_ENV` dev check and `console.warn`
 * stay JS glue (host behaviour); a non-string `name` is treated as
 * missing for duplicate detection.
 */

import { pureUtilsGlue } from './pureUtils';

type FontOptionsExports = {
  pure_normalize_font_families_json(inputJson: string, isDev: boolean): string;
};

let capabilityChecked = false;

function fontOptionsGlue(): FontOptionsExports {
  const glue = pureUtilsGlue() as unknown as FontOptionsExports;
  if (!capabilityChecked) {
    if (typeof glue.pure_normalize_font_families_json !== 'function') {
      throw new Error(
        'Font options wasm exports are missing (pure_normalize_font_families_json); the wasm ' +
          'asset and JS glue appear to come from different versions — align the package ' +
          'version or refresh the asset cache'
      );
    }
    capabilityChecked = true;
  }
  return glue;
}

/**
 * Shared FontOption shape used by FontPicker components in both
 * adapters.
 * @public
 */
export interface FontOption {
  name: string;
  fontFamily: string;
  category?: 'sans-serif' | 'serif' | 'monospace' | 'other';
}

function isDev(): boolean {
  return typeof process !== 'undefined' && process.env?.NODE_ENV !== 'production';
}

/**
 * Normalize a `fontFamilies` prop (mix of strings and FontOption
 * objects) into a uniform `FontOption[]`. Returns `undefined` for
 * `undefined` input so callers fall back to their built-in defaults.
 * Strings expand into the `'other'` group with no CSS fallback chain.
 * @public
 */
export function normalizeFontFamilies(
  fontFamilies: ReadonlyArray<string | FontOption> | undefined
): FontOption[] | undefined {
  if (fontFamilies === undefined) return undefined;
  const encoded = JSON.stringify(
    fontFamilies.map((f) =>
      typeof f === 'string'
        ? { str: f }
        : { name: typeof f?.name === 'string' ? f.name : null }
    )
  );
  const { expand, warnings } = JSON.parse(
    fontOptionsGlue().pure_normalize_font_families_json(encoded, isDev())
  ) as { expand: boolean[]; warnings: string[] };
  for (const warning of warnings) console.warn(warning);
  return fontFamilies.map((f, i) =>
    expand[i]
      ? { name: f as string, fontFamily: f as string, category: 'other' as const }
      : (f as FontOption)
  );
}
