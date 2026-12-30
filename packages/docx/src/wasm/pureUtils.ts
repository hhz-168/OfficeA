/**
 * Resident WASM facade for the Rust pure utils (`pure_utils.rs`).
 * Routes resident-edit-first, else parse, mirroring `parse.ts`; never
 * imports `edit.ts`. Browser sync calls need `preloadPureUtilsWasm()`
 * first (hard fail, no TS fallback); Node/Bun disk-init via `ensure()`.
 */

import * as parseModule from './engineParse';
import { parseWasmState, preloadParseWasm } from './parse';
import { residentEngine } from './residentEngine';
import type { WasmAsyncInput } from './loadWasmAsset';

type PureUtilsExports = Pick<
  typeof parseModule,
  | 'pure_emu_to_pixels'
  | 'pure_pixels_to_emu'
  | 'pure_points_to_pixels'
  | 'pure_twips_to_pixels'
  | 'pure_pixels_to_twips'
  | 'pure_emu_to_twips'
  | 'pure_twips_to_emu'
  | 'pure_half_points_to_pixels'
  | 'pure_half_points_to_points'
  | 'pure_points_to_half_points'
  | 'pure_eighths_to_pixels'
  | 'pure_round_pixels'
  | 'pure_clamp'
  | 'pure_format_px'
  | 'pure_xml_text_utf16'
  | 'pure_sanitize_href_allowed'
>;

let capabilityChecked = false;

function pureGlue(): PureUtilsExports {
  const engine = residentEngine();
  let glue: PureUtilsExports;
  if (engine?.state.status() === 'ready') {
    glue = engine.glue as PureUtilsExports;
  } else {
    try {
      parseWasmState.ensure();
    } catch {
      // Restate with the public preload entry: `preloadParseWasm` is not
      // part of the public API, `preloadPureUtilsWasm` is.
      throw new Error(
        'Pure utils wasm is not initialized; await preloadPureUtilsWasm() before first use ' +
          '(browser builds load the external wasm asset asynchronously; Node/Bun need no preload)'
      );
    }
    glue = parseModule;
  }
  if (!capabilityChecked) {
    // Version-skew guard: missing export means glue/asset mismatch.
    if (typeof glue.pure_emu_to_pixels !== 'function') {
      throw new Error(
        'Pure utils wasm exports are missing (pure_emu_to_pixels); the wasm asset and JS glue ' +
          'appear to come from different versions — align the package version or refresh the asset cache'
      );
    }
    capabilityChecked = true;
  }
  return glue;
}

/**
 * Shared resident routing for the D7 facade modules. The return type is
 * deliberately opaque so the declaration graph does not pull the engine
 * glue into the public API surface. @internal
 */
export function pureUtilsGlue(): unknown {
  return pureGlue();
}

/** Load the engine module serving the pure utils (browser). Idempotent. */
export function preloadPureUtilsWasm(input?: WasmAsyncInput): Promise<void> {
  return preloadParseWasm(input);
}

// Constants stay TS consts so reading them never forces a preload.

/** Pixels per inch at the standard 96 DPI assumption. */
export const PIXELS_PER_INCH = 96;

/** Twips per inch (1 inch = 1440 twips). */
export const TWIPS_PER_INCH = 1440;

/**
 * Automatic paragraph spacing applied for `w:beforeAutospacing` /
 * `w:afterAutospacing` (HTML-origin "auto" spacing). Word renders these as
 * ~14px before/after regardless of any explicit `w:before`/`w:after` value.
 */
export const AUTO_PARAGRAPH_SPACING_PX = 14;


export function emuToPixels(emu: number | undefined | null): number {
  return pureGlue().pure_emu_to_pixels(emu ?? undefined);
}

export function pixelsToEmu(px: number): number {
  return pureGlue().pure_pixels_to_emu(px);
}

export function pointsToPixels(points: number): number {
  return pureGlue().pure_points_to_pixels(points);
}

export function twipsToPixels(twips: number): number {
  return pureGlue().pure_twips_to_pixels(twips);
}

export function pixelsToTwips(px: number): number {
  return pureGlue().pure_pixels_to_twips(px);
}

export function emuToTwips(emu: number): number {
  return pureGlue().pure_emu_to_twips(emu);
}

export function twipsToEmu(twips: number): number {
  return pureGlue().pure_twips_to_emu(twips);
}

export function halfPointsToPixels(halfPoints: number): number {
  return pureGlue().pure_half_points_to_pixels(halfPoints);
}

export function halfPointsToPoints(halfPoints: number): number {
  return pureGlue().pure_half_points_to_points(halfPoints);
}

export function pointsToHalfPoints(points: number): number {
  return pureGlue().pure_points_to_half_points(points);
}

export function eighthsToPixels(eighths: number): number {
  return pureGlue().pure_eighths_to_pixels(eighths);
}

export function roundPixels(px: number, decimalPlaces: number = 2): number {
  return pureGlue().pure_round_pixels(px, decimalPlaces);
}

export function clamp(value: number, min: number, max: number): number {
  return pureGlue().pure_clamp(value, min, max);
}

export function formatPx(px: number): string {
  return pureGlue().pure_format_px(px);
}


/** Strip XML-1.0-invalid chars; UTF-16 boundary keeps lone-surrogate removal exact. */
export function xmlText(value: string): string {
  const units = new Uint16Array(value.length);
  for (let i = 0; i < value.length; i++) units[i] = value.charCodeAt(i);
  const out = pureGlue().pure_xml_text_utf16(units);
  let result = '';
  for (let i = 0; i < out.length; i += 8192) {
    result += String.fromCharCode(...out.subarray(i, i + 8192));
  }
  return result;
}

/** Scheme allowlist; Rust verdicts, original string returned unchanged. */
export function sanitizeHref(href: string | null | undefined): string | undefined {
  if (!href) return undefined;
  return pureGlue().pure_sanitize_href_allowed(href) ? href : undefined;
}
