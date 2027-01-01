// @betteroffice/docx declaration wasm/pureFontOptions.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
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
/**
 * Normalize a `fontFamilies` prop (mix of strings and FontOption
 * objects) into a uniform `FontOption[]`. Returns `undefined` for
 * `undefined` input so callers fall back to their built-in defaults.
 * Strings expand into the `'other'` group with no CSS fallback chain.
 * @public
 */
export declare function normalizeFontFamilies(fontFamilies: ReadonlyArray<string | FontOption> | undefined): FontOption[] | undefined;
