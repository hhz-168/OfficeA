// @betteroffice/docx declaration wasm/pureFindReplace.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Resident WASM facade for the Rust find/replace core
 * (`find_replace.rs`, D7 follow-up). Browser sync calls need
 * `preloadPureUtilsWasm()` first (hard fail, no TS fallback); Node/Bun
 * disk-init via `ensure()`. Text crosses as UTF-16 units so offsets
 * and lone surrogates are preserved; document/paragraph trees cross
 * as JSON (cyclic/BigInt values throw in JS, undefined fields drop).
 * JS glue, by design: executing an arbitrary `useRegex` RegExp in
 * `replaceAllInContent`, constructing the `RegExp` object in
 * `createSearchPattern` (Rust supplies source/flags; an invalid
 * source returns null here, as in TS), and `scrollToMatch` DOM work.
 * `findAllMatches`/`replaceFirstInContent` ignore `useRegex`, as TS.
 */
/**
 * A single match result in the document
 * @public
 */
export interface FindMatch {
    /** Index of the paragraph containing the match */
    paragraphIndex: number;
    /** Index of the run/content within the paragraph */
    contentIndex: number;
    /** Character offset within the content */
    startOffset: number;
    /** Character offset for end of match */
    endOffset: number;
    /** The matched text */
    text: string;
}
/**
 * Find options for controlling search behavior
 * @public
 */
export interface FindOptions {
    /** Whether to match case */
    matchCase: boolean;
    /** Whether to match whole words only */
    matchWholeWord: boolean;
    /** Whether to use regular expressions (future) */
    useRegex?: boolean;
}
/**
 * Find result with all matches
 * @public
 */
export interface FindResult {
    /** All matches found */
    matches: FindMatch[];
    /** Total match count */
    totalCount: number;
    /** Current match index (0-based) */
    currentIndex: number;
}
/**
 * Highlight options for document rendering
 * @public
 */
export interface HighlightOptions {
    /** Background color for current match */
    currentMatchColor: string;
    /** Background color for other matches */
    otherMatchColor: string;
}
/**
 * Create default find options
 * @public
 */
export declare function createDefaultFindOptions(): FindOptions;
/**
 * Escape string for use in regex pattern
 * @public
 */
export declare function escapeRegexString(str: string): string;
/**
 * Create a regex pattern from search text and options
 * @public
 */
export declare function createSearchPattern(searchText: string, options: FindOptions): RegExp | null;
/**
 * Find all matches of search text in content
 * @public
 */
export declare function findAllMatches(content: string, searchText: string, options: FindOptions): Array<{
    start: number;
    end: number;
}>;
/**
 * Replace text in content
 * @public
 */
export declare function replaceAllInContent(content: string, searchText: string, replaceText: string, options: FindOptions): string;
/**
 * Replace first match in content
 * @public
 */
export declare function replaceFirstInContent(content: string, searchText: string, replaceText: string, options: FindOptions, startIndex?: number): {
    content: string;
    replaced: boolean;
    matchStart: number;
    matchEnd: number;
};
/**
 * Get match count for status display
 * @public
 */
export declare function getMatchCountText(result: FindResult | null): string;
/**
 * Check if search text is empty or whitespace-only
 * @public
 */
export declare function isEmptySearch(searchText: string): boolean;
/**
 * Get default highlight options
 * @public
 */
export declare function getDefaultHighlightOptions(): HighlightOptions;
/**
 * Find all matches in a document
 * @public
 */
export declare function findInDocument(document: any, searchText: string, options: FindOptions): FindMatch[];
/**
 * Find matches in a single paragraph
 * @public
 */
export declare function findInParagraph(paragraph: any, searchText: string, options: FindOptions, paragraphIndex: number): FindMatch[];
/**
 * Scroll to a match in the document
 * @public
 */
export declare function scrollToMatch(containerElement: HTMLElement | null, match: FindMatch): void;
