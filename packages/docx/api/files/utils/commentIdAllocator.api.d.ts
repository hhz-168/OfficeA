// @betteroffice/docx declaration utils/commentIdAllocator.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Numeric OOXML comment-id allocation, independent of any editor engine.
 * Re-export shim: implementations live in Rust behind the resident WASM
 * facade (`../wasm/pureComment`). Browser sync calls need
 * `preloadPureUtilsWasm()` first; Node/Bun need no preload.
 */
export { PENDING_COMMENT_ID, createCommentIdAllocator } from '../wasm/pureComment';
export type { CommentIdAllocator } from '../wasm/pureComment';
