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

import { pureUtilsGlue } from './pureUtils';

type FindReplaceExports = {
  pure_escape_regex_string_utf16(value: Uint16Array): Uint16Array;
  pure_create_search_pattern_json(
    searchText: string,
    matchCase: boolean,
    matchWholeWord: boolean,
    useRegex: boolean
  ): string;
  pure_find_all_matches_utf16(
    content: Uint16Array,
    searchText: Uint16Array,
    matchCase: boolean,
    matchWholeWord: boolean
  ): Uint32Array;
  pure_replace_all_in_content_utf16(
    content: Uint16Array,
    searchText: Uint16Array,
    replaceText: Uint16Array,
    matchCase: boolean,
    matchWholeWord: boolean
  ): Uint16Array;
  pure_replace_first_in_content_utf16(
    content: Uint16Array,
    searchText: Uint16Array,
    replaceText: Uint16Array,
    matchCase: boolean,
    matchWholeWord: boolean,
    startIndex: number
  ): Float64Array;
  pure_get_match_count_text(hasResult: boolean, totalCount: number, currentIndex: number): string;
  pure_is_empty_search(searchText: string): boolean;
  pure_find_in_paragraph_json(
    paragraphJson: string,
    searchText: string,
    matchCase: boolean,
    matchWholeWord: boolean,
    paragraphIndex: number
  ): string;
  pure_find_in_document_json(
    documentJson: string,
    searchText: string,
    matchCase: boolean,
    matchWholeWord: boolean
  ): string;
};

let capabilityChecked = false;

function findReplaceGlue(): FindReplaceExports {
  const glue = pureUtilsGlue() as unknown as FindReplaceExports;
  if (!capabilityChecked) {
    if (typeof glue.pure_find_all_matches_utf16 !== 'function') {
      throw new Error(
        'Find/replace wasm exports are missing (pure_find_all_matches_utf16); the wasm ' +
          'asset and JS glue appear to come from different versions — align the package ' +
          'version or refresh the asset cache'
      );
    }
    capabilityChecked = true;
  }
  return glue;
}

function toUnits(value: string): Uint16Array {
  const units = new Uint16Array(value.length);
  for (let i = 0; i < value.length; i++) units[i] = value.charCodeAt(i);
  return units;
}

function fromUnits(units: Uint16Array): string {
  let out = '';
  for (let i = 0; i < units.length; i += 8192) {
    out += String.fromCharCode(...units.subarray(i, i + 8192));
  }
  return out;
}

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
export function createDefaultFindOptions(): FindOptions {
  return {
    matchCase: false,
    matchWholeWord: false,
    useRegex: false,
  };
}

/**
 * Escape string for use in regex pattern
 * @public
 */
export function escapeRegexString(str: string): string {
  return fromUnits(findReplaceGlue().pure_escape_regex_string_utf16(toUnits(str)));
}

/**
 * Create a regex pattern from search text and options
 * @public
 */
export function createSearchPattern(searchText: string, options: FindOptions): RegExp | null {
  const parsed = JSON.parse(
    findReplaceGlue().pure_create_search_pattern_json(
      searchText,
      options.matchCase,
      options.matchWholeWord,
      options.useRegex ?? false
    )
  ) as { source: string; flags: string } | null;
  if (!parsed) return null;
  try {
    return new RegExp(parsed.source, parsed.flags);
  } catch {
    return null;
  }
}

/**
 * Find all matches of search text in content
 * @public
 */
export function findAllMatches(
  content: string,
  searchText: string,
  options: FindOptions
): Array<{ start: number; end: number }> {
  const flat = findReplaceGlue().pure_find_all_matches_utf16(
    toUnits(content),
    toUnits(searchText),
    options.matchCase,
    options.matchWholeWord
  );
  const matches: Array<{ start: number; end: number }> = [];
  for (let i = 0; i + 1 < flat.length; i += 2) {
    matches.push({ start: flat[i], end: flat[i + 1] });
  }
  return matches;
}

/**
 * Replace text in content
 * @public
 */
export function replaceAllInContent(
  content: string,
  searchText: string,
  replaceText: string,
  options: FindOptions
): string {
  if (options.useRegex) {
    const pattern = createSearchPattern(searchText, options);
    if (!pattern) return content;
    return content.replace(pattern, replaceText);
  }
  if (!searchText) return content;
  return fromUnits(
    findReplaceGlue().pure_replace_all_in_content_utf16(
      toUnits(content),
      toUnits(searchText),
      toUnits(replaceText),
      options.matchCase,
      options.matchWholeWord
    )
  );
}

/**
 * Replace first match in content
 * @public
 */
export function replaceFirstInContent(
  content: string,
  searchText: string,
  replaceText: string,
  options: FindOptions,
  startIndex: number = 0
): { content: string; replaced: boolean; matchStart: number; matchEnd: number } {
  const out = findReplaceGlue().pure_replace_first_in_content_utf16(
    toUnits(content),
    toUnits(searchText),
    toUnits(replaceText),
    options.matchCase,
    options.matchWholeWord,
    startIndex
  );
  return {
    content: fromUnits(Uint16Array.from(out.subarray(3))),
    replaced: out[0] !== 0,
    matchStart: out[1],
    matchEnd: out[2],
  };
}

/**
 * Get match count for status display
 * @public
 */
export function getMatchCountText(result: FindResult | null): string {
  return findReplaceGlue().pure_get_match_count_text(
    result !== null,
    result?.totalCount ?? 0,
    result?.currentIndex ?? 0
  );
}

/**
 * Check if search text is empty or whitespace-only
 * @public
 */
export function isEmptySearch(searchText: string): boolean {
  return findReplaceGlue().pure_is_empty_search(searchText);
}

/**
 * Get default highlight options
 * @public
 */
export function getDefaultHighlightOptions(): HighlightOptions {
  return {
    currentMatchColor: '#FFFF00',
    otherMatchColor: '#FFFFAA',
  };
}

/**
 * Find all matches in a document
 * @public
 */
export function findInDocument(document: any, searchText: string, options: FindOptions): FindMatch[] {
  if (!document || !searchText) return [];
  return JSON.parse(
    findReplaceGlue().pure_find_in_document_json(
      JSON.stringify(document),
      searchText,
      options.matchCase,
      options.matchWholeWord
    )
  ) as FindMatch[];
}

/**
 * Find matches in a single paragraph
 * @public
 */
export function findInParagraph(
  paragraph: any,
  searchText: string,
  options: FindOptions,
  paragraphIndex: number
): FindMatch[] {
  return JSON.parse(
    findReplaceGlue().pure_find_in_paragraph_json(
      JSON.stringify(paragraph ?? null),
      searchText,
      options.matchCase,
      options.matchWholeWord,
      paragraphIndex
    )
  ) as FindMatch[];
}

/**
 * Scroll to a match in the document
 * @public
 */
export function scrollToMatch(containerElement: HTMLElement | null, match: FindMatch): void {
  if (!containerElement || !match) return;

  const paragraphElement = containerElement.querySelector(
    `[data-paragraph-index="${match.paragraphIndex}"]`
  );

  if (paragraphElement) {
    paragraphElement.scrollIntoView({ behavior: 'smooth', block: 'center' });
  }
}
