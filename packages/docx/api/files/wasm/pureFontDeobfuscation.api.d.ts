// @betteroffice/docx declaration wasm/pureFontDeobfuscation.d.ts
// Regenerate: bun scripts/api-surface.ts --write docx
/**
 * Resident WASM facade for the Rust embedded-font de-obfuscation
 * (`font_deobfuscation.rs`, D7 follow-up; ECMA-376 Part 4 §2.8.1).
 * Browser sync calls need `preloadPureUtilsWasm()` first (hard fail, no
 * TS fallback); Node/Bun disk-init via `ensure()`. Lone surrogates in
 * the key cross as U+FFFD, which can change the key echoed in the
 * invalid-key error message.
 */
/**
 * Whether a string is a usable embedded-font obfuscation key (a 128-bit
 * GUID, with or without braces/hyphens).
 *
 * @public
 */
export declare function isValidFontKey(fontKey: string | undefined | null): boolean;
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
export declare function deobfuscateFont(data: ArrayBuffer, fontKey: string): ArrayBuffer;
