import { describe, expect, test } from 'bun:test';
import {
  DOCX_COMMAND_DESCRIPTORS,
  formatChord,
  shortcutMatchesPlatform,
} from '../../../commands/descriptors';
import type { DocxCommandShortcut } from '../../../commands/types';
import { COMMAND_SHORTCUTS, DEFAULT_SHORTCUTS, getCommandShortcuts } from './data';

const CLIPBOARD_ROWS: ReadonlySet<string> = new Set([
  'cut',
  'copy',
  'paste',
  'pasteAsPlainText',
  'selectAll',
]);

describe('keyboard help', () => {
  test('lists every command binding the descriptors define, and no other', () => {
    const bound = Object.values(DOCX_COMMAND_DESCRIPTORS)
      .filter(({ id }) => !CLIPBOARD_ROWS.has(id))
      .flatMap((descriptor) => descriptor.shortcuts as readonly DocxCommandShortcut[])
      .filter((shortcut) => shortcutMatchesPlatform(shortcut))
      .map((shortcut) => formatChord(shortcut.chord, false))
      .sort();
    const listed = COMMAND_SHORTCUTS.flatMap((shortcut) =>
      shortcut.altKeys ? [shortcut.keys, shortcut.altKeys] : [shortcut.keys]
    ).sort();
    expect(listed).toEqual(bound);
  });

  test('omits commands without a binding', () => {
    const ids = DEFAULT_SHORTCUTS.map((shortcut) => shortcut.id);
    for (const unbound of ['strikethrough', 'zoom-in']) {
      expect(ids).not.toContain(unbound);
    }
    expect(DEFAULT_SHORTCUTS.find((shortcut) => shortcut.id === 'heading-1')?.keys).toBe(
      'Ctrl+Alt+1'
    );
    expect(DEFAULT_SHORTCUTS.find((shortcut) => shortcut.id === 'normal-style')?.keys).toBe(
      'Ctrl+Shift+N'
    );
    expect(
      DEFAULT_SHORTCUTS.find((shortcut) => shortcut.id === 'line-spacing-one-and-half')?.keys
    ).toBe('Ctrl+5');
    expect(DEFAULT_SHORTCUTS.find((shortcut) => shortcut.id === 'increase-font-size')?.keys).toBe(
      'Ctrl+Shift+>'
    );
    expect(DEFAULT_SHORTCUTS.find((shortcut) => shortcut.id === 'decrease-font-size')?.keys).toBe(
      'Ctrl+Shift+<'
    );
    expect(DEFAULT_SHORTCUTS.find((shortcut) => shortcut.id === 'delete-word')).toMatchObject({
      keys: 'Ctrl+Backspace',
      altKeys: 'Ctrl+Delete',
    });
    expect(DEFAULT_SHORTCUTS.find((shortcut) => shortcut.id === 'redo')).toMatchObject({
      keys: 'Ctrl+Shift+Z',
      altKeys: 'Ctrl+Y',
    });
    expect(DEFAULT_SHORTCUTS.find((shortcut) => shortcut.id === 'superscript')?.keys).toBe(
      'Ctrl+Shift+='
    );
  });

  test('lists only the platform clear formatting binding next to subscript', () => {
    for (const mac of [false, true]) {
      const shortcuts = getCommandShortcuts(mac);
      const subscript = shortcuts.findIndex((shortcut) => shortcut.id === 'subscript');
      expect(shortcuts[subscript + 1]).toMatchObject({
        id: 'clearFormatting',
        nameKey: 'dialogs.keyboardShortcuts.shortcuts.clearFormatting',
        descriptionKey: 'dialogs.keyboardShortcuts.shortcuts.clearFormattingDescription',
        category: 'formatting',
        keys: mac ? 'Ctrl+\\' : 'Ctrl+Space',
      });
      expect(shortcuts[subscript + 1].altKeys).toBeUndefined();
    }
  });
});
