// @betteroffice/docx declaration utils/comments.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Comment + tracked-change display helpers.
 * Re-export shim: implementations live in Rust behind the resident WASM
 * facade (`../wasm/pureCommentDisplay`); `formatDate` stays JS glue
 * there. Browser sync calls need `preloadPureUtilsWasm()` first;
 * Node/Bun need no preload.
 * @packageDocumentation
 * @public
 */
export { getCommentText, getRichCommentText, formatDate, getInitials, getAvatarColor, getReviewColor, getCommentSemanticId, truncateText, type TrackedChangeEntry, } from '../wasm/pureCommentDisplay';
