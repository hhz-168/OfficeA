// @betteroffice/docx declaration wasm/pureStylePreview.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Resident WASM facade for the Rust style-preview helpers
 * (`style_preview.rs`, D7 follow-up). Browser sync calls need
 * `preloadPureUtilsWasm()` first (hard fail, no TS fallback); Node/Bun
 * disk-init via `ensure()`. Constants stay TS; numbers that may be
 * NaN/Infinity/-0 cross as f64 or bit-pattern hex. Lone surrogates in
 * style ids/names/colors cross as U+FFFD; non-string `name`/`styleId`
 * values are treated as absent/empty.
 */
import type { Style } from '../types/document';
/**
 * Inline preview style for a paragraph-style dropdown item.
 * @public
 */
export interface StylePreviewProps {
    fontSize: string;
    lineHeight: string;
    fontWeight?: 'bold';
    fontStyle?: 'italic';
    color?: string;
}
/**
 * A resolved paragraph-style option (document order, with extracted visual
 * fields). Adapters add their own localized label on top of `name`.
 * @public
 */
export interface ResolvedStyleOption {
    styleId: string;
    name: string;
    priority: number;
    fontSize?: number;
    bold?: boolean;
    italic?: boolean;
    color?: string;
}
/** Dropdown preview sizes (px) for well-known styles, matching Google Docs. @public */
export declare const STYLE_PREVIEW_SIZES: Record<string, number>;
/** Styles rendered bold in the dropdown preview by default. @public */
export declare const STYLE_DEFAULT_BOLD: ReadonlySet<string>;
/** Default preview text color (hex, no `#`) for styles that don't set one. @public */
export declare const STYLE_DEFAULT_COLOR: Record<string, string>;
/** Google-Docs heading preview color. @public */
export declare const HEADING_COLOR = "#4a6c8c";
/**
 * Build the inline preview style for a style option. `fontSize` is in
 * half-points (OOXML); known styles use {@link STYLE_PREVIEW_SIZES} instead.
 * @public
 */
export declare function getStylePreviewProps(input: {
    styleId: string;
    fontSize?: number;
    bold?: boolean;
    italic?: boolean;
    color?: string;
}): StylePreviewProps;
/**
 * Filter the document's styles to the visible paragraph styles, extract their
 * visual fields, and sort by UI priority — the list a toolbar style picker
 * shows. Returns `[]` when there are no styles (adapters fall back to presets).
 * @public
 */
export declare function resolveParagraphStyleOptions(styles: Style[] | undefined): ResolvedStyleOption[];
