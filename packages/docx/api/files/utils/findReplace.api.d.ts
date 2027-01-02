// @betteroffice/docx declaration utils/findReplace.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Find & Replace Utility Functions
 * Re-export shim: implementations live in Rust behind the resident
 * WASM facade (`../wasm/pureFindReplace`). Browser sync calls need
 * `preloadPureUtilsWasm()` first; Node/Bun need no preload.
 * @packageDocumentation
 * @public
 */
export { createDefaultFindOptions, escapeRegexString, createSearchPattern, findAllMatches, replaceAllInContent, replaceFirstInContent, getMatchCountText, isEmptySearch, getDefaultHighlightOptions, findInDocument, findInParagraph, scrollToMatch, type FindMatch, type FindOptions, type FindResult, type HighlightOptions } from '../wasm/pureFindReplace';
