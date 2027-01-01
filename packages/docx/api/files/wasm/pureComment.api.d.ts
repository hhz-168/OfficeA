// @betteroffice/docx declaration wasm/pureComment.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Resident WASM facade for the Rust comment utils (`comment_utils.rs`,
 * D7 follow-up). Allocator state stays in the facade object so creating
 * an allocator never forces a preload; `next`/`seedAbove`/`createComment`
 * cross statelessly as f64 (NaN/Infinity/-0 exact). Browser sync calls
 * need `preloadPureUtilsWasm()` first (hard fail, no TS fallback);
 * Node/Bun disk-init via `ensure()`. Lone surrogates in text/author
 * cross as U+FFFD.
 */
import type { Comment } from '../types/content';
/** Pending (not yet saved) comment id sentinel. @public */
export declare const PENDING_COMMENT_ID = -1;
/** Numeric OOXML comment-id allocator, independent of any editor engine. @public */
export interface CommentIdAllocator {
    next(): number;
    seedAbove(maxId: number): void;
}
/** Create a comment-id allocator starting at 1. @public */
export declare function createCommentIdAllocator(): CommentIdAllocator;
/**
 * Build a comment thread entry with a freshly allocated numeric OOXML
 * id. The id is allocated before the date is taken, as in the TS
 * original; an out-of-range clock throws `RangeError` like
 * `Date.prototype.toISOString`. @public
 */
export declare function createComment(allocator: CommentIdAllocator, text: string, authorName: string, parentId?: number): Comment;
