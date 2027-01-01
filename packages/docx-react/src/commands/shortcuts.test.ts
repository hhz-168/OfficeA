import { describe, expect, test } from 'bun:test';
import { createDocxCommandController } from './createDocxCommandStore';
import { resolveDocxShortcuts } from './shortcuts';

function key(init: Partial<KeyboardEvent>): KeyboardEvent {
  return { key: '', code: '', metaKey: false, ctrlKey: false, shiftKey: false, altKey: false, ...init } as KeyboardEvent;
}

describe('resolveDocxShortcuts', () => {
  test('binds the clipboard commands by default', () => {
    const { owners } = resolveDocxShortcuts(undefined, { mac: false });
    expect(owners.get('Mod+Shift+v')).toBe('pasteAsPlainText');
    expect(owners.get('Mod+a')).toBe('selectAll');
  });

  test('binds addComment per platform', () => {
    expect(resolveDocxShortcuts(undefined, { mac: false }).owners.get('Mod+Alt+m')).toBe('addComment');
    expect(resolveDocxShortcuts(undefined, { mac: true }).owners.get('Mod+Alt+a')).toBe('addComment');
  });

  test('alignment variants move independently', () => {
    const { owners } = resolveDocxShortcuts({ 'alignment.center': 'Mod+Alt+E' }, { mac: false });
    expect(owners.get('Mod+Alt+e')).toBe('alignment.center');
    expect(owners.has('Mod+e')).toBe(false);
    expect(owners.get('Mod+l')).toBe('alignment.left');
  });

  test('a command that needs arguments cannot be bound directly', () => {
    const { issues } = resolveDocxShortcuts({ fontSize: 'Mod+Alt+F' } as never, { mac: false });
    expect(issues).toEqual([{ code: 'unknown-id', id: 'fontSize' }]);
  });

  test('keeps the keys the text input moves with', () => {
    const { issues } = resolveDocxShortcuts({ bold: 'Mod+ArrowLeft' }, { mac: false });
    expect(issues.map(({ code }) => code)).toEqual(['reserved-chord']);
  });

  test('binds paragraph style and line spacing variants by default', () => {
    const { owners } = resolveDocxShortcuts(undefined, { mac: false });
    expect(owners.get('Mod+Alt+1')).toBe('paragraphStyle.heading1');
    expect(owners.get('Mod+Alt+2')).toBe('paragraphStyle.heading2');
    expect(owners.get('Mod+Alt+3')).toBe('paragraphStyle.heading3');
    expect(owners.get('Mod+Shift+n')).toBe('paragraphStyle.normal');
    expect(owners.get('Mod+1')).toBe('lineSpacing.single');
    expect(owners.get('Mod+2')).toBe('lineSpacing.double');
    expect(owners.get('Mod+5')).toBe('lineSpacing.oneAndHalf');
    expect(owners.get('Mod+Shift+>')).toBe('increaseFontSize');
    expect(owners.get('Mod+Shift+<')).toBe('decreaseFontSize');
  });

  test('style and spacing variants move and disable independently', () => {
    const { owners } = resolveDocxShortcuts(
      { 'paragraphStyle.heading1': 'Mod+Alt+9', 'lineSpacing.double': null },
      { mac: false }
    );
    expect(owners.get('Mod+Alt+9')).toBe('paragraphStyle.heading1');
    expect(owners.has('Mod+Alt+1')).toBe(false);
    expect(owners.get('Mod+Alt+2')).toBe('paragraphStyle.heading2');
    expect(owners.has('Mod+2')).toBe(false);
    expect(owners.get('Mod+1')).toBe('lineSpacing.single');
  });

  test('a parameterized command cannot be bound directly', () => {
    const { issues } = resolveDocxShortcuts(
      { paragraphStyle: 'Mod+Alt+P', lineSpacing: 'Mod+Alt+S' } as never,
      { mac: false }
    );
    expect(issues).toEqual([
      { code: 'unknown-id', id: 'paragraphStyle' },
      { code: 'unknown-id', id: 'lineSpacing' },
    ]);
  });

  test('accepts plugin ids before the plugin is active', () => {
    const { owners } = resolveDocxShortcuts({ 'plugin:acme/run': 'Mod+Alt+R' }, { mac: false });
    expect(owners.get('Mod+Alt+r')).toBe('plugin:acme/run');
  });
});

describe('command controller', () => {
  test('descriptors and dispatch follow the host map', () => {
    const controller = createDocxCommandController();
    controller.setShortcuts({ pasteAsPlainText: 'Mod+Alt+V', bold: null });
    expect(controller.store.getDescriptor('pasteAsPlainText').shortcuts.map(({ chord }) => chord)).toEqual(['Mod+Alt+v']);
    expect(controller.store.getDescriptor('bold').shortcuts).toEqual([]);
    expect(controller.shortcutAt(key({ key: 'b', ctrlKey: true }), false)).toBeNull();
    expect(controller.shortcutAt(key({ key: 'v', ctrlKey: true, altKey: true }), false)?.id).toBe('pasteAsPlainText');
  });

  test('a variant dispatches its alignment value', () => {
    const controller = createDocxCommandController();
    expect(controller.shortcutAt(key({ key: 'j', ctrlKey: true }), false)).toEqual({
      id: 'alignment',
      args: { value: 'both' },
      chord: 'Mod+j',
    });
  });

  test('variants dispatch their command arguments', () => {
    const controller = createDocxCommandController();
    expect(
      controller.shortcutAt(key({ key: '2', ctrlKey: true, altKey: true }), false)
    ).toEqual({ id: 'paragraphStyle', args: { styleId: 'Heading2' }, chord: 'Mod+Alt+2' });
    expect(controller.shortcutAt(key({ key: 'N', ctrlKey: true, shiftKey: true }), false)).toEqual(
      { id: 'paragraphStyle', args: { styleId: 'Normal' }, chord: 'Mod+Shift+n' }
    );
    expect(controller.shortcutAt(key({ key: '5', ctrlKey: true }), false)).toEqual({
      id: 'lineSpacing',
      args: { value: 360 },
      chord: 'Mod+5',
    });
    expect(controller.shortcutAt(key({ key: '>', ctrlKey: true, shiftKey: true }), false)).toEqual(
      { id: 'increaseFontSize', args: null, chord: 'Mod+Shift+>' }
    );
    expect(controller.shortcutAt(key({ key: '<', ctrlKey: true, shiftKey: true }), false)).toEqual(
      { id: 'decreaseFontSize', args: null, chord: 'Mod+Shift+<' }
    );
  });

  test('descriptors list the effective variant chords per command', () => {
    const controller = createDocxCommandController();
    controller.setShortcuts({ 'lineSpacing.single': null, 'paragraphStyle.normal': 'Mod+Alt+0' });
    expect(controller.store.getDescriptor('lineSpacing').shortcuts).toEqual([
      { chord: 'Mod+5', args: { value: 360 } },
      { chord: 'Mod+2', args: { value: 480 } },
    ]);
    expect(
      controller.store
        .getDescriptor('paragraphStyle')
        .shortcuts.map(({ chord }) => chord)
        .sort()
    ).toEqual(['Mod+Alt+0', 'Mod+Alt+1', 'Mod+Alt+2', 'Mod+Alt+3']);
  });

  test('plugin chords stay with the plugin dispatcher and bump the revision', () => {
    const controller = createDocxCommandController();
    const before = controller.shortcutRevision();
    controller.setShortcuts({ 'plugin:acme/run': 'Mod+Alt+R', insertLink: null });
    expect(controller.shortcutRevision()).toBeGreaterThan(before);
    expect(controller.hostPluginChords('plugin:acme/run')).toEqual(['Mod+Alt+r']);
    expect(controller.shortcutAt(key({ key: 'r', ctrlKey: true, altKey: true }), false)).toBeNull();
    expect(controller.shortcutOwner('Mod+k')).toBeUndefined();
  });
});
