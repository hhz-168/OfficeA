/**
 * Resident WASM facade for the Rust embedded-font de-obfuscation
 * (`font_deobfuscation.rs`, D7 follow-up; ECMA-376 Part 4 §2.8.1).
 * Browser sync calls need `preloadPureUtilsWasm()` first (hard fail, no
 * TS fallback); Node/Bun disk-init via `ensure()`. Lone surrogates in
 * the key cross as U+FFFD, which can change the key echoed in the
 * invalid-key error message.
 */

import { pureUtilsGlue } from './pureUtils';

type FontDeobfuscationExports = {
  pure_is_valid_font_key(fontKey: string | undefined): boolean;
  pure_deobfuscate_font(data: Uint8Array, fontKey: string): Uint8Array;
};

let capabilityChecked = false;

function fontGlue(): FontDeobfuscationExports {
  const glue = pureUtilsGlue() as unknown as FontDeobfuscationExports;
  if (!capabilityChecked) {
    if (typeof glue.pure_is_valid_font_key !== 'function') {
      throw new Error(
        'Font de-obfuscation wasm exports are missing (pure_is_valid_font_key); the ' +
          'wasm asset and JS glue appear to come from different versions — align the ' +
          'package version or refresh the asset cache'
      );
    }
    capabilityChecked = true;
  }
  return glue;
}

/**
 * Whether a string is a usable embedded-font obfuscation key (a 128-bit
 * GUID, with or without braces/hyphens).
 *
 * @public
 */
export function isValidFontKey(fontKey: string | undefined | null): boolean {
  return fontGlue().pure_is_valid_font_key(fontKey ?? undefined);
}

/**
 * De-obfuscate an embedded `.odttf` font into a usable
 * OpenType/TrueType binary by XOR-ing its first 32 bytes with the
 * reversed `w:fontKey` GUID.
 *
 * Returns a new buffer; the input is not mutated. Throws if `fontKey`
 * is not a valid 128-bit GUID.
 *
 * @param data - Raw obfuscated font bytes from `word/fonts/*.odttf`.
 * @param fontKey - The `w:fontKey` GUID from the `w:embed*` element.
 * @public
 */
export function deobfuscateFont(data: ArrayBuffer, fontKey: string): ArrayBuffer {
  let out: Uint8Array;
  try {
    out = fontGlue().pure_deobfuscate_font(new Uint8Array(data), fontKey);
  } catch (error) {
    // The wasm boundary throws the verbatim message string; restore the
    // TS original's `Error` shape.
    if (typeof error === 'string') throw new Error(error);
    throw error;
  }
  return out.buffer.slice(out.byteOffset, out.byteOffset + out.byteLength) as ArrayBuffer;
}
