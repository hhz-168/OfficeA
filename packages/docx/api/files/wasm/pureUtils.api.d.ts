// @betteroffice/docx declaration wasm/pureUtils.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Resident WASM facade for the Rust pure utils (`pure_utils.rs`).
 * Routes resident-edit-first, else parse, mirroring `parse.ts`; never
 * imports `edit.ts`. Browser sync calls need `preloadPureUtilsWasm()`
 * first (hard fail, no TS fallback); Node/Bun disk-init via `ensure()`.
 */
import type { WasmAsyncInput } from './loadWasmAsset';
/**
 * Shared resident routing for the D7 facade modules. The return type is
 * deliberately opaque so the declaration graph does not pull the engine
 * glue into the public API surface. @internal
 */
export declare function pureUtilsGlue(): unknown;
/** Load the engine module serving the pure utils (browser). Idempotent. */
export declare function preloadPureUtilsWasm(input?: WasmAsyncInput): Promise<void>;
/** Pixels per inch at the standard 96 DPI assumption. */
export declare const PIXELS_PER_INCH = 96;
/** Twips per inch (1 inch = 1440 twips). */
export declare const TWIPS_PER_INCH = 1440;
/**
 * Automatic paragraph spacing applied for `w:beforeAutospacing` /
 * `w:afterAutospacing` (HTML-origin "auto" spacing). Word renders these as
 * ~14px before/after regardless of any explicit `w:before`/`w:after` value.
 */
export declare const AUTO_PARAGRAPH_SPACING_PX = 14;
export declare function emuToPixels(emu: number | undefined | null): number;
export declare function pixelsToEmu(px: number): number;
export declare function pointsToPixels(points: number): number;
export declare function twipsToPixels(twips: number): number;
export declare function pixelsToTwips(px: number): number;
export declare function emuToTwips(emu: number): number;
export declare function twipsToEmu(twips: number): number;
export declare function halfPointsToPixels(halfPoints: number): number;
export declare function halfPointsToPoints(halfPoints: number): number;
export declare function pointsToHalfPoints(points: number): number;
export declare function eighthsToPixels(eighths: number): number;
export declare function roundPixels(px: number, decimalPlaces?: number): number;
export declare function clamp(value: number, min: number, max: number): number;
export declare function formatPx(px: number): string;
/** Strip XML-1.0-invalid chars; UTF-16 boundary keeps lone-surrogate removal exact. */
export declare function xmlText(value: string): string;
/** Scheme allowlist; Rust verdicts, original string returned unchanged. */
export declare function sanitizeHref(href: string | null | undefined): string | undefined;
