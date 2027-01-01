// @betteroffice/docx declaration utils/stylePreview.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Paragraph-style preview + option resolution.
 * Re-export shim: implementations live in Rust behind the resident WASM
 * facade (`../wasm/pureStylePreview`). Browser sync calls need
 * `preloadPureUtilsWasm()` first; Node/Bun need no preload.
 * @packageDocumentation
 * @public
 */
export { STYLE_PREVIEW_SIZES, STYLE_DEFAULT_BOLD, STYLE_DEFAULT_COLOR, HEADING_COLOR, getStylePreviewProps, resolveParagraphStyleOptions, type StylePreviewProps, type ResolvedStyleOption, } from '../wasm/pureStylePreview';
