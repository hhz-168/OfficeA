// @betteroffice/docx declaration utils/units.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Unit conversion utilities (OOXML units to CSS/pixels at 96 DPI).
 * Re-export shim: implementations live in Rust behind the resident WASM
 * facade (`../wasm/pureUtils`). Browser sync calls need
 * `preloadPureUtilsWasm()` first; Node/Bun need no preload.
 * @packageDocumentation
 * @public
 */
export { PIXELS_PER_INCH, TWIPS_PER_INCH, AUTO_PARAGRAPH_SPACING_PX, emuToPixels, pixelsToEmu, pointsToPixels, twipsToPixels, pixelsToTwips, emuToTwips, twipsToEmu, halfPointsToPixels, halfPointsToPoints, pointsToHalfPoints, eighthsToPixels, roundPixels, clamp, formatPx, } from '../wasm/pureUtils';
