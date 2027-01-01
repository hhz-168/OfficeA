/**
 * Resident WASM facade for the Rust comment utils (`comment_utils.rs`,
 * D7 follow-up). Allocator state stays in the facade object so creating
 * an allocator never forces a preload; `next`/`seedAbove`/`createComment`
 * cross statelessly as f64 (NaN/Infinity/-0 exact). Browser sync calls
 * need `preloadPureUtilsWasm()` first (hard fail, no TS fallback);
 * Node/Bun disk-init via `ensure()`. Lone surrogates in text/author
 * cross as U+FFFD.
 */

import { pureUtilsGlue } from './pureUtils';
import type { Comment } from '../types/content';

type CommentExports = {
  pure_comment_allocator_next(nextId: number): Float64Array;
  pure_comment_allocator_seed_above(nextId: number, maxId: number): number;
  pure_create_comment_json(
    id: number,
    text: string,
    authorName: string,
    hasParent: boolean,
    parentId: number,
    epochMs: number
  ): string | undefined | null;
};

let capabilityChecked = false;

function commentGlue(): CommentExports {
  const glue = pureUtilsGlue() as unknown as CommentExports;
  if (!capabilityChecked) {
    if (typeof glue.pure_comment_allocator_next !== 'function') {
      throw new Error(
        'Comment utils wasm exports are missing (pure_comment_allocator_next); the wasm ' +
          'asset and JS glue appear to come from different versions — align the package ' +
          'version or refresh the asset cache'
      );
    }
    capabilityChecked = true;
  }
  return glue;
}

/** Pending (not yet saved) comment id sentinel. @public */
export const PENDING_COMMENT_ID = -1;

/** Numeric OOXML comment-id allocator, independent of any editor engine. @public */
export interface CommentIdAllocator {
  next(): number;
  seedAbove(maxId: number): void;
}

/** Create a comment-id allocator starting at 1. @public */
export function createCommentIdAllocator(): CommentIdAllocator {
  let nextId = 1;
  return {
    next() {
      const [id, next] = commentGlue().pure_comment_allocator_next(nextId);
      nextId = next;
      return id;
    },
    seedAbove(maxId: number) {
      nextId = commentGlue().pure_comment_allocator_seed_above(nextId, maxId);
    },
  };
}

const view = new DataView(new ArrayBuffer(8));
function fromBits(hex: string): number {
  view.setBigUint64(0, BigInt(`0x${hex}`));
  return view.getFloat64(0);
}

type CreatedCommentJson = {
  id: string;
  author: string;
  date: string;
  content: Comment['content'];
  hasParent: boolean;
  parentId: string | null;
};

/**
 * Build a comment thread entry with a freshly allocated numeric OOXML
 * id. The id is allocated before the date is taken, as in the TS
 * original; an out-of-range clock throws `RangeError` like
 * `Date.prototype.toISOString`. @public
 */
export function createComment(
  allocator: CommentIdAllocator,
  text: string,
  authorName: string,
  parentId?: number
): Comment {
  const id = allocator.next();
  const json = commentGlue().pure_create_comment_json(
    id,
    text,
    authorName,
    parentId !== undefined,
    parentId ?? 0,
    Date.now()
  );
  if (json == null) throw new RangeError('Invalid time value');
  const created = JSON.parse(json) as CreatedCommentJson;
  return {
    id: fromBits(created.id),
    author: created.author,
    date: created.date,
    content: created.content,
    ...(created.hasParent && { parentId: fromBits(created.parentId as string) }),
  };
}
