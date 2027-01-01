// @betteroffice/docx declaration wasm/pureFontPicker.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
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
import type { FontOption } from './pureFontOptions';
import type { Document } from '../types';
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
export declare function selectRenderableFonts(names: readonly string[], options?: RenderableFontOptions): FontOption[];
/**
 * Walk a parsed document for the fonts it references and return those
 * the browser can render (embedded or system-resolved) as picker
 * options.
 *
 * @public
 */
export declare function getRenderableDocumentFonts(doc: Document, options?: RenderableFontOptions): FontOption[];
/**
 * Drop fonts whose names already appear in `existingNames`
 * (case-insensitive), also deduping the input. Used by both adapters'
 * pickers to render the "Document fonts" group without repeating a
 * font the built-in list covers.
 *
 * @public
 */
export declare function excludeFontsByName(fonts: readonly FontOption[] | undefined, existingNames: Iterable<string>): FontOption[];
