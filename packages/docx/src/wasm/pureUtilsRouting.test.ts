import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { editWasmState, preloadEditWasm } from './edit';
import { wasmModuleMemories } from './loadWasmAsset';
import { parseWasmState } from './parse';
import { emuToPixels, preloadPureUtilsWasm, sanitizeHref, twipsToPixels } from './pureUtils';
import { engineKind } from './engineEdit';

// Run with `bun test --isolate`: module state is shared within a process.
test.skipIf(engineKind === 'native')(
  'pure utils ride the resident edit engine without loading parse',
  async () => {
    expect(editWasmState.status()).toBe('idle');
    expect(parseWasmState.status()).toBe('idle');
    await preloadEditWasm(
      new Uint8Array(readFileSync(resolve(import.meta.dir, 'generated/edit/docx_edit_bg.wasm')))
    );
    expect(editWasmState.status()).toBe('ready');
    // Preload resolves via the resident engine, not the parse module.
    await preloadPureUtilsWasm();
    expect(twipsToPixels(1440)).toBe(96);
    expect(emuToPixels(914400)).toBe(96);
    expect(sanitizeHref('https://example.test')).toBe('https://example.test');
    expect(parseWasmState.status()).toBe('idle');
    expect(wasmModuleMemories().map(({ label }) => label)).toEqual(['docx-edit']);
  }
);
