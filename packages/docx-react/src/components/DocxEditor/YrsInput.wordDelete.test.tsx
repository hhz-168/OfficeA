import { GlobalRegistrator } from '@happy-dom/global-registrator';
import { afterAll, afterEach, beforeAll, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import JSZip from 'jszip';
import { createRef } from 'react';
import { preloadEditWasm } from '@betteroffice/docx/wasm/edit';
import {
  createYrsInputPositionMap,
  createYrsSession,
  displayPositionToYrsLoc,
  yrsLocToDisplayPosition,
  type YrsSession,
} from '@betteroffice/docx/yrs';
import { YrsInput, type YrsInputRef } from './YrsInput';

const ownsDom = !GlobalRegistrator.isRegistered;
if (ownsDom) GlobalRegistrator.register();
const { act, cleanup, fireEvent, render } = await import('@testing-library/react');
const sessions: YrsSession[] = [];
const W = 'http://schemas.openxmlformats.org/wordprocessingml/2006/main';
const paragraph = (text: string) => `<w:p><w:r><w:t xml:space="preserve">${text}</w:t></w:r></w:p>`;
const table = `<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>${[1, 2].map(row => `<w:tr>${['A', 'B'].map(column => `<w:tc>${paragraph(`T-${column}${row}`)}</w:tc>`).join('')}</w:tr>`).join('')}</w:tbl>`;

beforeAll(() => preloadEditWasm(new Uint8Array(readFileSync(resolve(
  import.meta.dir, '../../../../docx/src/wasm/generated/edit/docx_edit_bg.wasm'
)))), 30_000);
afterEach(() => {
  cleanup();
  for (const session of sessions.splice(0)) session.destroy();
  delete (navigator as { clipboard?: unknown }).clipboard;
});
afterAll(async () => {
  if (ownsDom) await GlobalRegistrator.unregister();
});

async function mount(body: string) {
  const zip = new JSZip();
  zip.file('[Content_Types].xml', '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>');
  zip.file('word/document.xml', `<w:document xmlns:w="${W}"><w:body>${body}<w:sectPr/></w:body></w:document>`);
  const session = await createYrsSession();
  sessions.push(session);
  session.openDocx(await zip.generateAsync({ type: 'uint8array' }), true);
  const written: string[] = [];
  Object.defineProperty(navigator, 'clipboard', {
    configurable: true,
    value: { writeText: async (text: string) => { written.push(text); } },
  });
  const input = createRef<YrsInputRef>();
  const map = (story = 'body') => createYrsInputPositionMap(story, session.paragraphSpans(story));
  const view = render(
    <YrsInput
      ref={input}
      enabled
      readOnly={false}
      seedSelection={false}
      session={session}
      inputPositionMap={map}
      displayPositionToLoc={(position, story) => displayPositionToYrsLoc(map(story), position)}
      locToDisplayPosition={loc => yrsLocToDisplayPosition(map(loc.story), loc)}
      onStateChange={() => {}}
      onDirectInput={() => {}}
    />
  );
  const textarea = view.getByTestId('yrs-input');
  const flush = () => act(async () => { await input.current!.flushPendingInput(); });
  const press = async (init: KeyboardEventInit) => {
    fireEvent.keyDown(textarea, init);
    await flush();
  };
  const texts = () => session.paragraphs('body').map(para => para.text);
  return { session, textarea, written, flush, press, texts };
}

test('Ctrl+Backspace deletes the previous word and Alt+Delete the next', async () => {
  const { session, press, texts } = await mount(paragraph('alpha beta gamma'));
  const para = session.paragraphs('body')[0]!;
  session.setSelection({ story: 'body', paraId: para.paraId, offset: 16 });
  await press({ key: 'Backspace', ctrlKey: true });
  expect(texts()).toEqual(['alpha beta ']);
  expect(session.selection()?.head.offset).toBe(11);
  session.setSelection({ story: 'body', paraId: para.paraId, offset: 0 });
  await press({ key: 'Delete', altKey: true });
  expect(texts()).toEqual(['beta ']);
});

test('plain Backspace still deletes one character', async () => {
  const { session, press, texts } = await mount(paragraph('alpha'));
  const para = session.paragraphs('body')[0]!;
  session.setSelection({ story: 'body', paraId: para.paraId, offset: 5 });
  await press({ key: 'Backspace' });
  expect(texts()).toEqual(['alph']);
});

test('word delete over a selection deletes only the selection', async () => {
  const { session, press, texts } = await mount(paragraph('alpha beta gamma'));
  const para = session.paragraphs('body')[0]!;
  session.setSelection(
    { story: 'body', paraId: para.paraId, offset: 6 },
    { story: 'body', paraId: para.paraId, offset: 10 }
  );
  await press({ key: 'Backspace', ctrlKey: true });
  expect(texts()).toEqual(['alpha  gamma']);
});

test('word delete at a paragraph boundary merges the paragraphs', async () => {
  const { session, press, texts } = await mount(paragraph('alpha') + paragraph('beta'));
  const [, second] = session.paragraphs('body');
  session.setSelection({ story: 'body', paraId: second!.paraId, offset: 0 });
  await press({ key: 'Backspace', altKey: true });
  expect(texts()).toEqual(['alphabeta']);
  expect(session.selection()?.head.offset).toBe(5);
});

test('word delete forward at a paragraph end merges the next paragraph', async () => {
  const { session, press, texts } = await mount(paragraph('alpha') + paragraph('beta'));
  const [first] = session.paragraphs('body');
  session.setSelection({ story: 'body', paraId: first!.paraId, offset: 5 });
  await press({ key: 'Delete', ctrlKey: true });
  expect(texts()).toEqual(['alphabeta']);
  expect(session.selection()?.head.offset).toBe(5);
});

test('beforeinput deleteWordBackward and deleteWordForward delete a word', async () => {
  const { session, textarea, flush, texts } = await mount(paragraph('alpha beta gamma'));
  const para = session.paragraphs('body')[0]!;
  session.setSelection({ story: 'body', paraId: para.paraId, offset: 16 });
  fireEvent(textarea, new InputEvent('beforeinput', {
    bubbles: true, cancelable: true, inputType: 'deleteWordBackward',
  }));
  await flush();
  expect(texts()).toEqual(['alpha beta ']);
  session.setSelection({ story: 'body', paraId: para.paraId, offset: 0 });
  fireEvent(textarea, new InputEvent('beforeinput', {
    bubbles: true, cancelable: true, inputType: 'deleteWordForward',
  }));
  await flush();
  expect(texts()).toEqual(['beta ']);
});

test('Ctrl+Backspace deletes a segmented Chinese word', async () => {
  const { session, press, texts } = await mount(paragraph('我喜歡學習中文'));
  const para = session.paragraphs('body')[0]!;
  session.setSelection({ story: 'body', paraId: para.paraId, offset: 7 });
  await press({ key: 'Backspace', ctrlKey: true });
  expect(texts()).toEqual(['我喜歡學習']);
});

test('Shift+Delete still cuts the selection instead of deleting a word', async () => {
  const { session, textarea, flush, texts, written } = await mount(paragraph('alpha beta'));
  const para = session.paragraphs('body')[0]!;
  session.setSelection({ story: 'body', paraId: para.paraId, offset: 0 });
  for (let i = 0; i < 5; i++) fireEvent.keyDown(textarea, { key: 'ArrowRight', shiftKey: true });
  fireEvent.keyDown(textarea, { key: 'Delete', shiftKey: true });
  await flush();
  expect(written).toEqual(['alpha']);
  expect(texts()).toEqual([' beta']);
});

test('word delete after a table keeps the table and moves into the last cell', async () => {
  const { session, press } = await mount(
    paragraph('Paragraph before the table.') + table + paragraph('Paragraph after the table.')
  );
  const target = session.paragraphs('body')[1]!;
  session.setSelection({ story: 'body', paraId: target.paraId, offset: 1 });
  const before = session.storySegments('body');
  await press({ key: 'Backspace', ctrlKey: true });
  expect(session.storySegments('body')).toEqual(before);
  const cellStory = session.storyIds().find(story =>
    session.paragraphs(story).some(para => para.text === 'T-B2'))!;
  const cell = session.paragraphs(cellStory)[0]!;
  expect(session.selection()?.head).toEqual({ story: cellStory, paraId: cell.paraId, offset: 4 });
});
