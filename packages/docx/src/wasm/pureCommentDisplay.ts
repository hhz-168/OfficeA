/**
 * Resident WASM facade for the Rust comment display helpers
 * (`comment_display.rs`, D7 follow-up). Browser sync calls need
 * `preloadPureUtilsWasm()` first (hard fail, no TS fallback); Node/Bun
 * disk-init via `ensure()`. `formatDate` stays JS glue: it formats via
 * `Date#toLocaleString(undefined, …)`, whose output depends on the host
 * locale/time zone. Initials/truncate cross as UTF-16 code units so
 * lone surrogates survive exactly; other strings cross as UTF-8, so
 * lone surrogates become U+FFFD. Comment bodies cross as JSON: cyclic
 * or BigInt bodies throw at `JSON.stringify`, `undefined` fields are
 * dropped, and a non-array `blockContent` with a `length` is treated
 * as absent.
 */

import { pureUtilsGlue } from './pureUtils';
import type { BlockContent, Comment, Paragraph } from '../types/content';

type CommentDisplayExports = {
  pure_get_comment_text_json(paragraphsJson: string, absent: boolean): string;
  pure_get_rich_comment_text_json(
    contentJson: string,
    contentAbsent: boolean,
    blockContentJson: string,
    blockContentAbsent: boolean
  ): string;
  pure_comment_body_text_json(bodyJson: string, absent: boolean): string;
  pure_get_initials_utf16(name: string): Uint16Array;
  pure_get_avatar_color(name: string): string;
  pure_get_review_color(
    hasName: boolean,
    name: string,
    hasColor: boolean,
    color: string,
    hasPaletteIndex: boolean,
    paletteIndex: number
  ): string | undefined | null;
  pure_get_comment_semantic_id_str(commentId: string): string;
  pure_get_comment_semantic_id_num(commentId: number): string;
  pure_truncate_text_utf16(text: string, hasMaxLength: boolean, maxLength: number): Uint16Array;
};

let capabilityChecked = false;

function displayGlue(): CommentDisplayExports {
  const glue = pureUtilsGlue() as unknown as CommentDisplayExports;
  if (!capabilityChecked) {
    if (typeof glue.pure_get_comment_text_json !== 'function') {
      throw new Error(
        'Comment display wasm exports are missing (pure_get_comment_text_json); the wasm ' +
          'asset and JS glue appear to come from different versions — align the package ' +
          'version or refresh the asset cache'
      );
    }
    capabilityChecked = true;
  }
  return glue;
}

function fromUnits(units: Uint16Array): string {
  let out = '';
  for (let i = 0; i < units.length; i += 8192) {
    out += String.fromCharCode(...units.subarray(i, i + 8192));
  }
  return out;
}

/** Extract plain text from a Comment's paragraph content. @public */
export function getCommentText(paragraphs?: Paragraph[] | BlockContent[]): string {
  return displayGlue().pure_get_comment_text_json(
    paragraphs === undefined ? '' : JSON.stringify(paragraphs),
    paragraphs === undefined
  );
}

/** Extract text from the richest available comment body projection. @public */
export function getRichCommentText(comment: Pick<Comment, 'content' | 'blockContent'>): string {
  return displayGlue().pure_get_rich_comment_text_json(
    comment.content === undefined ? '' : JSON.stringify(comment.content),
    comment.content === undefined,
    comment.blockContent === undefined ? '' : JSON.stringify(comment.blockContent),
    comment.blockContent === undefined
  );
}

/** Plain text of a raw comment body (string passes through). @public */
export function commentBodyText(body: unknown): string {
  return displayGlue().pure_comment_body_text_json(
    body === undefined ? '' : JSON.stringify(body),
    body === undefined
  );
}

/** Locale date string for comment cards; JS glue (host locale). @public */
export function formatDate(dateStr?: string): string {
  if (!dateStr) return '';
  const d = new Date(dateStr);
  if (Number.isNaN(d.getTime())) return '';
  return d.toLocaleString(undefined, {
    hour: 'numeric',
    minute: '2-digit',
    month: 'short',
    day: 'numeric',
  });
}

/** Author initials (first letters, uppercased, max 2 code units). @public */
export function getInitials(name: string): string {
  return fromUnits(displayGlue().pure_get_initials_utf16(name));
}

/** Deterministic Kibana-style avatar color per author name. @public */
export function getAvatarColor(name: string): string {
  return displayGlue().pure_get_avatar_color(name);
}

/** Prefer an authored reviewer color/palette assignment over name hashing. @public */
export function getReviewColor(
  reviewer: { name?: string; color?: string; paletteIndex?: number } | undefined
): string {
  return displayGlue().pure_get_review_color(
    reviewer?.name !== undefined,
    reviewer?.name ?? '',
    reviewer?.color !== undefined,
    reviewer?.color ?? '',
    reviewer?.paletteIndex !== undefined,
    reviewer?.paletteIndex ?? 0
  ) as string;
}

/** Stable id shared by mirror anchors and framework comment cards. @public */
export function getCommentSemanticId(commentId: string | number): string {
  const glue = displayGlue();
  return typeof commentId === 'number'
    ? glue.pure_get_comment_semantic_id_num(commentId)
    : glue.pure_get_comment_semantic_id_str(commentId);
}

/** Truncate to `maxLength` UTF-16 code units plus an ellipsis. @public */
export function truncateText(text: string, maxLength = 50): string {
  return fromUnits(
    displayGlue().pure_truncate_text_utf16(text, true, maxLength)
  );
}

/**
 * One tracked change surfaced by `extractTrackedChanges`. Each entry
 * groups all sites of one revision into a single row that the sidebar
 * renders as one card. Resolve via {@link acceptChangeById} /
 * {@link rejectChangeById} for any type — the by-id resolver walks
 * every site sharing the id so coalesced edits clear in one click.
 *
 * @public
 */
export interface TrackedChangeEntry {
  /**
   * Revision shape. Inline shapes (`insertion`, `deletion`, `replacement`)
   * wrap text runs; the rest are structural revisions on node attrs.
   *
   * - `insertion` — text was added (`<w:ins>`).
   * - `deletion` — text was struck through but not removed (`<w:del>`).
   * - `replacement` — a deletion + insertion by the same author at the
   *   same position+time; sidebar shows one combined card. `deletedText`
   *   and `insertionRevisionId` are set on this variant.
   * - `paragraphMarkInsertion` / `paragraphMarkDeletion` — Enter /
   *   Backspace produced a tracked paragraph break (`<w:pPr><w:rPr><w:ins/>` /
   *   `<w:del/>`).
   * - `paragraphPropertiesChanged` — formatting (alignment, spacing,
   *   etc.) on the paragraph was changed (`<w:pPrChange>`).
   * - `rowInserted` / `rowDeleted` / `rowPropertiesChanged` — table
   *   row authored / removed / formatted (`<w:trPr><w:ins/>` / `<w:del/>`
   *   / `<w:trPrChange>`).
   * - `cellInserted` / `cellDeleted` / `cellMerged` /
   *   `cellPropertiesChanged` — per-cell revisions
   *   (`<w:cellIns>` / `<w:cellDel>` / `<w:cellMerge>` / `<w:tcPrChange>`).
   * - `tablePropertiesChanged` — table-level formatting
   *   (`<w:tblPrChange>`).
   */
  type:
    | 'insertion'
    | 'deletion'
    | 'replacement'
    | 'paragraphMarkInsertion'
    | 'paragraphMarkDeletion'
    | 'paragraphPropertiesChanged'
    | 'runPropertiesChanged'
    | 'rowInserted'
    | 'rowDeleted'
    | 'rowPropertiesChanged'
    | 'cellInserted'
    | 'cellDeleted'
    | 'cellMerged'
    | 'cellPropertiesChanged'
    | 'tableInserted'
    | 'tableDeleted'
    | 'tablePropertiesChanged';
  /**
   * Affected text. For inline types this is the run's text; for
   * structural types it's the surrounding paragraph / cell content
   * (truncated by the sidebar before display).
   */
  text: string;
  /**
   * Only set when `type === 'replacement'` — the text the user removed.
   * The inserted text lives in {@link TrackedChangeEntry.text}.
   */
  deletedText?: string;
  /** Author that minted the revision (`w:author`). */
  author: string;
  /** ISO timestamp the revision was minted (`w:date`). May be undefined for legacy imports. */
  date?: string;
  /**
   * Document position where the revision starts. For inline types this
   * is the start of the marked text run; for structural types it's the
   * containing paragraph / row / cell / table node's start position.
   * Used by the sidebar to anchor the card at the correct vertical
   * offset.
   */
  from: number;
  /**
   * Document position where the revision ends. For inline coalesced
   * runs that span multiple paragraphs, this is the END position of the
   * LAST run in the group; the intervening structural positions are not
   * preserved.
   */
  to: number;
  /**
   * The `w:id` of the revision. Pass to
   * {@link acceptChangeById} / {@link rejectChangeById} to resolve every
   * site sharing this id — including pPrIns paragraph attrs and
   * subsequent typed runs in the same editing session.
   */
  revisionId: number;
  /**
   * Only set when `type === 'replacement'` — the insertion half carries
   * a DIFFERENT `w:id` from the deletion (sharing would trip the OOXML
   * move-pair serializer). Card Accept handlers dispatch BOTH ids to
   * clear the deletion and the insertion + any coalesced paragraph-marks.
   */
  insertionRevisionId?: number;
  /**
   * Extra `w:id`s that map to the same logical revision as this card.
   * Populated when the extractor coalesces a burst of distinct ids by
   * (author, date) — e.g. a foreign document where the source editor
   * minted a fresh id per atomic edit. Accept/reject handlers must
   * resolve every id in this list in addition to {@link revisionId}.
   */
  coalescedRevisionIds?: number[];
}
