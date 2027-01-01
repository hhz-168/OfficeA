/**
 * Resident WASM facade for the Rust document font-picker helpers
 * (`font_picker.rs`, D7 follow-up). Browser sync calls need
 * `preloadPureUtilsWasm()` first (hard fail, no TS fallback); Node/Bun
 * disk-init via `ensure()`.
 *
 * JS glue that stays, by design: the `canRender` probe (defaults to
 * the DOM/canvas `canRenderFont`), the `resolveFontFamily` css-fallback
 * lookup, and `extractFonts` document walking — the latter two are
 * later D7 batches. Selection replays in Rust with the probe results
 * gathered so far, so probe order/count match the TS original; the
 * css-fallback lookup runs after probing instead of interleaved.
 * Font objects never cross JSON (`excludeFontsByName` returns kept
 * indices, preserving identity). Lone surrogates in names cross as
 * U+FFFD; non-string names are dropped instead of throwing.
 */

import { pureUtilsGlue } from './pureUtils';
import { extractFonts } from '../utils/fontExtractor';
import { resolveFontFamily } from '../utils/fontResolver';
import { canRenderFont } from '../utils/fontLoader';
import type { FontOption } from './pureFontOptions';
import type { Document } from '../types';

type FontPickerExports = {
  pure_select_renderable_fonts_json(
    namesJson: string,
    embeddedJson: string,
    excludeJson: string,
    probeResultsJson: string
  ): string;
  pure_exclude_fonts_by_name_json(namesJson: string, existingJson: string): string;
};

let capabilityChecked = false;

function fontPickerGlue(): FontPickerExports {
  const glue = pureUtilsGlue() as unknown as FontPickerExports;
  if (!capabilityChecked) {
    if (typeof glue.pure_select_renderable_fonts_json !== 'function') {
      throw new Error(
        'Font picker wasm exports are missing (pure_select_renderable_fonts_json); the wasm ' +
          'asset and JS glue appear to come from different versions — align the package ' +
          'version or refresh the asset cache'
      );
    }
    capabilityChecked = true;
  }
  return glue;
}

/**
 * Options for {@link selectRenderableFonts} /
 * {@link getRenderableDocumentFonts}.
 * @public
 */
export interface RenderableFontOptions {
  /** Font families already loaded from the document (embedded faces). */
  embeddedFamilies?: ReadonlySet<string>;
  /** Names already present in the picker (built-in / configured) to skip. */
  exclude?: Iterable<string>;
  /** Override the system-font probe. Defaults to `canRenderFont`. */
  canRender?: (name: string) => boolean;
}

/**
 * Filter a list of referenced font names down to renderable
 * {@link FontOption}s. Pure and DOM-free when `canRender` is injected.
 *
 * @public
 */
export function selectRenderableFonts(
  names: readonly string[],
  options: RenderableFontOptions = {}
): FontOption[] {
  const canRender = options.canRender ?? canRenderFont;
  const exclude = [...(options.exclude ?? [])];
  const embedded = [...(options.embeddedFamilies ?? [])];
  const glue = fontPickerGlue();
  const probeResults: boolean[] = [];
  for (;;) {
    const { probe, selected } = JSON.parse(
      glue.pure_select_renderable_fonts_json(
        JSON.stringify(names),
        JSON.stringify(embedded),
        JSON.stringify(exclude),
        JSON.stringify(probeResults)
      )
    ) as { probe: string | null; selected: string[] };
    if (probe === null) {
      return selected.map((name) => ({
        name,
        fontFamily: resolveFontFamily(name).cssFallback,
        category: 'other' as const,
      }));
    }
    probeResults.push(Boolean(canRender(probe)));
  }
}

/**
 * Walk a parsed document for the fonts it references and return those
 * the browser can render (embedded or system-resolved) as picker
 * options.
 *
 * @public
 */
export function getRenderableDocumentFonts(
  doc: Document,
  options: RenderableFontOptions = {}
): FontOption[] {
  return selectRenderableFonts(extractFonts(doc), options);
}

/**
 * Drop fonts whose names already appear in `existingNames`
 * (case-insensitive), also deduping the input. Used by both adapters'
 * pickers to render the "Document fonts" group without repeating a
 * font the built-in list covers.
 *
 * @public
 */
export function excludeFontsByName(
  fonts: readonly FontOption[] | undefined,
  existingNames: Iterable<string>
): FontOption[] {
  if (!fonts || fonts.length === 0) return [];
  const names = fonts.map((f) => (typeof f?.name === 'string' ? f.name : ''));
  const kept = JSON.parse(
    fontPickerGlue().pure_exclude_fonts_by_name_json(
      JSON.stringify(names),
      JSON.stringify([...existingNames])
    )
  ) as number[];
  return kept.map((index) => fonts[index]);
}
