import { afterEach, beforeAll, expect, test } from 'bun:test';
import { toBytes } from '../docx/rezip/parts';
import { rezipContainer, unzipContainer } from '../wasm/opc';
import { createYrsSession, saveYrsDocx, type YrsSession } from './index';
import { preloadEngines } from './renderPngTestSupport';

const W = 'http://schemas.openxmlformats.org/wordprocessingml/2006/main';
const R = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships';
const carol = { name: 'Carol', date: '2026-01-07T10:00:00Z' };
const paragraph = (text: string) => `<w:p><w:r><w:t>${text}</w:t></w:r></w:p>`;
const cell = (text: string) => `<w:tc>${paragraph(text)}</w:tc>`;

function source(): Uint8Array {
  const table =
    '<w:tbl><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>' +
    `<w:tr>${cell('A')}${cell('B')}</w:tr><w:tr>${cell('C')}${cell('D')}</w:tr></w:tbl>`;
  const rels = (xml: string) =>
    toBytes(`<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${xml}</Relationships>`);
  return rezipContainer({
    '[Content_Types].xml': toBytes(
      '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">' +
        '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>' +
        '<Default Extension="xml" ContentType="application/xml"/>' +
        '<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>' +
        '<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>'
    ),
    '_rels/.rels': rels(`<Relationship Id="doc" Type="${R}/officeDocument" Target="word/document.xml"/>`),
    'word/_rels/document.xml.rels': rels(`<Relationship Id="styles" Type="${R}/styles" Target="styles.xml"/>`),
    'word/styles.xml': toBytes(`<w:styles xmlns:w="${W}"><w:docDefaults/></w:styles>`),
    'word/document.xml': toBytes(
      `<w:document xmlns:w="${W}" xmlns:r="${R}"><w:body>${paragraph('Before')}${table}${paragraph('After')}</w:body></w:document>`
    ),
  });
}

const sessions: YrsSession[] = [];
beforeAll(preloadEngines, 30_000);
afterEach(() => {
  for (const session of sessions.splice(0)) session.destroy();
});

async function open(bytes = source()): Promise<YrsSession> {
  const session = await createYrsSession({ clientId: 412 });
  sessions.push(session);
  session.openDocx(bytes, true);
  return session;
}

const xml = (bytes: Uint8Array) => new TextDecoder().decode(unzipContainer(bytes)['word/document.xml']);
const save = (session: YrsSession) => saveYrsDocx(session, { updateModifiedDate: false });
const columns = (session: YrsSession) =>
  (session.tablePayload('body', 0)!.rows as { cells: unknown[] }[])[0]!.cells.length;

test('a suggested column insertion saves cellIns per row and reopens as one revision', async () => {
  const session = await open();
  const receipt = session.insertColumn({ story: 'body', tableIndex: 0, row: 0, column: 0 }, 'right', carol);
  expect(receipt.revisionIds).toHaveLength(1);
  const saved = await save(session);
  expect(saved.structureDropped).toBeUndefined();
  const marks = [...xml(saved.bytes).matchAll(/<w:cellIns\b[^>]*>/g)].map((match) => match[0]);
  expect(marks).toHaveLength(2);
  for (const mark of marks) {
    expect(mark).toContain('w:author="Carol"');
    expect(mark).toContain(`w:date="${carol.date}"`);
    expect(mark).toMatch(/w:id="\d+"/);
  }
  expect(xml(saved.bytes)).not.toContain('w:cellDel');

  const reopened = await open(saved.bytes);
  expect(columns(reopened)).toBe(3);
  const revisions = reopened.listRevisions().filter((revision) => revision.kind === 'cellIns');
  expect(revisions).toHaveLength(1);
  reopened.rejectChange({ revisionId: revisions[0]!.revisionId });
  expect(columns(reopened)).toBe(2);
});

test('a suggested column deletion saves cellDel per row and accepting it after reopen removes the column', async () => {
  const session = await open();
  const at = { story: 'body', tableIndex: 0, row: 0, column: 1 };
  const receipt = session.deleteColumn({ anchor: at, head: at }, carol);
  expect(receipt.revisionIds).toHaveLength(1);
  expect(columns(session)).toBe(2);
  const saved = await save(session);
  expect(saved.structureDropped).toBeUndefined();
  const marks = [...xml(saved.bytes).matchAll(/<w:cellDel\b[^>]*>/g)].map((match) => match[0]);
  expect(marks).toHaveLength(2);
  for (const mark of marks) expect(mark).toContain('w:author="Carol"');

  const reopened = await open(saved.bytes);
  const revisions = reopened.listRevisions().filter((revision) => revision.kind === 'cellDel');
  expect(revisions).toHaveLength(1);
  reopened.acceptChange({ revisionId: revisions[0]!.revisionId });
  expect(columns(reopened)).toBe(1);
});
