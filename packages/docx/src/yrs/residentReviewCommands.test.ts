import { afterEach, expect, test } from 'bun:test';
import { closeCommandEngines, command, execute, openCommandEngine, snapshot, TIMEOUT } from './residentCommandTestSupport';
import { createProposalRegistry } from './proposals';
import { readResidentReviewSnapshot } from './residentReview';
import { projectDocxEditState } from './residentCommandEditState';
import { readAdjacentRevision } from './sidebarReads';
import { applyFrameDelta, decodeFrameDelta } from '../layout/render/frameDelta';

afterEach(closeCommandEngines);

test('review_refusals_leave_document_history_and_registry_unchanged', async () => {
  const arm = await openCommandEngine();
  arm.state.proposals = createProposalRegistry(arm.engine.proposalEngine);
  const range = { story: 'body', start: { paraId: arm.state.selection!.anchor.paraId, offset: 0 }, end: { paraId: arm.state.selection!.anchor.paraId, offset: 5 } };
  const version = arm.engine.proposalEngine.version();
  const before = snapshot(arm);
  expect(execute(arm, command(arm, 'addComment', { ranges: [range], author: 'Ada', date: '2026-01-01', body: 'Review', expectVersion: 'stale' }))).toMatchObject({ status: 'refused', reason: 'stale-version' });
  expect(snapshot(arm)).toEqual(before);
  expect(execute(arm, command(arm, 'addComment', { ranges: [{ ...range, end: { ...range.end, offset: 500 } }], author: 'Ada', date: '2026-01-01', body: 'Review', expectVersion: version }))).toMatchObject({ status: 'refused', reason: 'invalid-range' });
  expect(snapshot(arm)).toEqual(before);
  expect(execute(arm, command(arm, 'removeComment', { id: 'missing', expectVersion: version }))).toMatchObject({ status: 'refused', reason: 'unknown-comment' });
  expect(snapshot(arm)).toEqual(before);
  expect(execute(arm, command(arm, 'acceptRevision', { revisionId: 'missing', expectVersion: version }))).toMatchObject({ status: 'refused', reason: 'unknown-revision' });
  arm.state.readOnly = true;
  expect(execute(arm, command(arm, 'addComment', { ranges: [range], author: 'Ada', date: '2026-01-01', body: 'Review', expectVersion: version }))).toMatchObject({ status: 'refused', reason: 'read-only' });
  expect(arm.engine.listComments()).toEqual([]);
}, TIMEOUT);

test('review_commands_support_reanchoring_and_resolve_all_revision_sites', async () => {
  const arm = await openCommandEngine(['Alpha beta']);
  const paraId = arm.state.selection!.anchor.paraId;
  const range = { story: 'body', start: { paraId, offset: 0 }, end: { paraId, offset: 5 } };
  const current = () => arm.engine.proposalEngine.version();
  expect(execute(arm, command(arm, 'addComment', { ranges: [range], author: 'Ada', date: '2026-01-01', body: 'Review', expectVersion: current() }))).toMatchObject({ status: 'applied' });
  const id = arm.engine.listComments()[0]!.id;
  expect(execute(arm, command(arm, 'setCommentRanges', { id, ranges: [{ ...range, start: { paraId, offset: 6 }, end: { paraId, offset: 10 } }], expectVersion: current() }))).toMatchObject({ status: 'applied' });
  expect(arm.engine.resolveComment(id)).toMatchObject([{ story: 'body', start: 6, end: 10 }]);
  execute(arm, command(arm, 'insertText', { text: '!', suggesting: { name: 'Ada', date: '2026-01-01' } }));
  const revisionId = arm.engine.geometryReader.listRevisions()[0]!.revisionId;
  expect(execute(arm, command(arm, 'acceptRevision', { revisionId, expectVersion: current() }))).toMatchObject({ status: 'applied' });
  expect(arm.engine.geometryReader.listRevisions()).toEqual([]);
}, TIMEOUT);

test('review snapshots of a preview succeed without a comment projection', async () => {
  const arm = await openCommandEngine(['Alpha beta', 'Second'], { preview: 1 });
  const frame = applyFrameDelta(null, decodeFrameDelta(arm.engine.buildDisplayListFrame('{}', 0)));
  const review = await readResidentReviewSnapshot(arm.resident, createProposalRegistry(arm.engine.proposalEngine), frame, 0);
  expect(review.comments).toEqual([]);
  expect(review).not.toHaveProperty('uiComments');
  expect(review).not.toHaveProperty('commentIds');
}, TIMEOUT);

test('a read-only state applies granted host proposals and refuses ungranted proposals and edits', async () => {
  const arm = await openCommandEngine(['Alpha beta', 'Second']);
  arm.state.proposals = createProposalRegistry(arm.engine.proposalEngine);
  arm.state.readOnly = true;
  const paragraph = arm.engine.paragraphIdentities().paragraphs[1]!.session!;
  const proposals = [{ id: 'one', paragraph, op: 'replaceText' as const, search: 'Second', replaceWith: 'Next', suggest: { author: 'Ada', date: '2026-01-01' } }];
  const version = () => arm.engine.proposalEngine.version();
  const before = snapshot(arm);
  expect(execute(arm, command(arm, 'propose', { expectVersion: version(), proposals }))).toMatchObject({ status: 'refused', reason: 'read-only' });
  expect(execute(arm, command(arm, 'propose', { expectVersion: version(), proposals, hostProposal: false }))).toMatchObject({ status: 'refused', reason: 'read-only' });
  expect(execute(arm, command(arm, 'propose', { expectVersion: version(), proposals, hostProposal: 'yes' as never }))).toMatchObject({ status: 'refused', reason: 'invalid-payload' });
  expect(execute(arm, command(arm, 'insertText', { text: '!', hostProposal: true } as never))).toMatchObject({ status: 'refused', reason: 'invalid-payload' });
  expect(snapshot(arm)).toEqual(before);
  expect(arm.state.proposals.snapshot().proposals).toEqual([]);
  expect(execute(arm, command(arm, 'propose', { expectVersion: version(), proposals, hostProposal: true }))).toMatchObject({ status: 'applied' });
  const proposed = arm.state.proposals.snapshot();
  expect(proposed.proposals.map(({ id, state }) => ({ id, state }))).toEqual([{ id: 'one', state: 'proposed' }]);
  expect(execute(arm, command(arm, 'setProposalStates', { expectVersion: version(), expectPreviewVersion: proposed.previewVersion,
    changes: [{ id: 'one', state: 'accepted' }] }))).toMatchObject({ status: 'refused', reason: 'read-only' });
  expect(execute(arm, command(arm, 'setProposalStates', { expectVersion: version(), expectPreviewVersion: proposed.previewVersion,
    changes: [{ id: 'one', state: 'accepted' }], hostProposal: true }))).toMatchObject({ status: 'applied' });
  expect(arm.state.proposals.snapshot().proposals[0]!.state).toBe('accepted');
  expect(execute(arm, command(arm, 'insertText', { text: '!' }))).toMatchObject({ status: 'refused', reason: 'read-only' });
  expect(execute(arm, command(arm, 'undo', {}))).toMatchObject({ status: 'refused', reason: 'read-only' });
  expect(execute(arm, command(arm, 'withdrawProposals', { expectVersion: version(), ids: ['one'] }))).toMatchObject({ status: 'refused', reason: 'read-only' });
  expect(execute(arm, command(arm, 'withdrawProposals', { expectVersion: version(), ids: ['one'], hostProposal: true }))).toMatchObject({ status: 'applied' });
  expect(arm.state.proposals.snapshot().proposals).toEqual([]);
  expect(arm.state.readOnly).toBe(true);
}, TIMEOUT);

test('a paragraph-properties change on the last paragraph anchors its review card', async () => {
  const bodyXml = '<w:p w14:paraId="00000001"><w:pPr><w:jc w:val="center"/><w:pPrChange w:id="5" w:author="Ada" w:date="2026-01-01T00:00:00Z"><w:pPr/></w:pPrChange></w:pPr>' +
    '<w:r><w:t>Centered</w:t></w:r></w:p>';
  const arm = await openCommandEngine([], { bodyXml, preview: 1 });
  const frame = applyFrameDelta(null, decodeFrameDelta(arm.engine.buildDisplayListFrame('{}', 0)));
  const review = await readResidentReviewSnapshot(arm.resident, createProposalRegistry(arm.engine.proposalEngine), frame, 0);
  const revision = review.revisions.find(candidate => candidate.kind === 'pPrChange')!;
  expect(revision.range.start).toEqual(revision.range.end);
  expect(review.revisionGeometry[revision.revisionId]!.length).toBeGreaterThan(0);
}, TIMEOUT);

test('the current change holds every paragraph of a multi-paragraph suggestion, host proposals aside', async () => {
  const arm = await openCommandEngine(['Alpha', 'Beta', 'Gamma', 'Delta']);
  const [first, middle, last, outside] = arm.engine.paragraphs('body').map(({ paraId }) => paraId);
  const at = (paraId: string, offset: number) => ({ story: 'body', paraId, offset });
  expect(execute(arm, command(arm, 'select', { selection: { anchor: at(first!, 2), focus: at(last!, 2) } })).status).toBe('noop');
  expect(execute(arm, command(arm, 'deleteBackward', { suggesting: { name: 'Ada', date: '2026-01-01' } })).status).toBe('applied');
  const deletion = arm.engine.geometryReader.listRevisions().find(({ kind }) => kind === 'deletion')!.revisionId;
  const current = (paraId: string, offset: number) => {
    execute(arm, command(arm, 'select', { selection: { anchor: at(paraId, offset), focus: at(paraId, offset) } }));
    return projectDocxEditState(arm.engine, arm.state).currentRevisionId;
  };
  expect(current(middle!, 1)).toBe(deletion);
  expect(current(first!, 2)).toBe(deletion);
  expect(current(last!, 2)).toBe(deletion);
  expect(current(first!, 1)).toBeUndefined();
  expect(current(outside!, 1)).toBeUndefined();
  arm.state.proposals = { snapshot: () => ({ proposals: [{ revisionIds: [deletion] }] }) } as never;
  expect(current(middle!, 1)).toBeUndefined();
}, TIMEOUT);

test('review navigation steps from the selection in document order and wraps like the hybrid editor', async () => {
  const insertion = (id: number, author: string, text: string) =>
    `<w:ins w:id="${id}" w:author="${author}" w:date="2026-01-0${id}T00:00:00Z"><w:r><w:t>${text}</w:t></w:r></w:ins>`;
  const bodyXml = '<w:p w14:paraId="00000001"><w:r><w:t xml:space="preserve">Alpha </w:t></w:r>' + insertion(1, 'Ada', 'one') +
    '<w:r><w:t xml:space="preserve"> between </w:t></w:r>' + insertion(2, 'Bob', 'two') + '<w:r><w:t xml:space="preserve"> tail</w:t></w:r></w:p>';
  const arm = await openCommandEngine([], { bodyXml });
  const reader = arm.resident.geometryReader;
  const [one, two] = reader.listRevisions().sort((a, b) => a.range.start.offset - b.range.start.offset).map(({ revisionId }) => revisionId);
  const paraId = arm.engine.paragraphs('body')[0]!.paraId;
  const caret = (offset: number) => ({ anchor: { story: 'body', paraId, offset }, focus: { story: 'body', paraId, offset } });
  const step = (selection: ReturnType<typeof caret> | null, direction: 'next' | 'previous', excluded: string[] = []) =>
    readAdjacentRevision(reader, selection, direction, new Set(excluded))?.revisionId;
  expect([step(caret(12), 'next'), step(caret(12), 'previous')]).toEqual([two, one]);
  expect([step(caret(7), 'next'), step(caret(7), 'previous')]).toEqual([two, one]);
  expect([step(caret(26), 'next'), step(caret(2), 'previous')]).toEqual([one, two]);
  expect([step(null, 'next'), step(null, 'previous')]).toEqual([one, two]);
  expect(step({ anchor: caret(6).anchor, focus: caret(9).focus }, 'next')).toBe(two);
  expect(step(caret(12), 'next', [two!])).toBe(one);
  expect(step(caret(12), 'next', [one!, two!])).toBeUndefined();
}, TIMEOUT);

test('resolveRevisions settles revisions and proposals together, and one undo restores the revisions', async () => {
  const arm = await openCommandEngine(['Alpha beta', 'Second']);
  arm.state.proposals = createProposalRegistry(arm.engine.proposalEngine);
  const version = () => arm.engine.proposalEngine.version();
  execute(arm, command(arm, 'insertText', { text: '!', suggesting: { name: 'Ada', date: '2026-01-01' } }));
  const paragraph = arm.engine.paragraphIdentities().paragraphs[1]!.session!;
  expect(execute(arm, command(arm, 'propose', {
    expectVersion: version(),
    proposals: [{ id: 'one', paragraph, op: 'replaceText', search: 'Second', replaceWith: 'Next', suggest: { author: 'Ada', date: '2026-01-01' } }],
  }))).toMatchObject({ status: 'applied' });
  const proposed = arm.state.proposals.snapshot();
  const owned = new Set(proposed.proposals.flatMap(entry => entry.revisionIds));
  const revisionIds = [...new Set(arm.engine.geometryReader.listRevisions().map(revision => revision.revisionId))]
    .filter(id => !owned.has(id));
  expect(revisionIds.length).toBeGreaterThan(0);

  expect(execute(arm, command(arm, 'resolveRevisions', {
    decision: 'accepted', revisionIds, proposalIds: ['one'],
    expectVersion: version(), expectPreviewVersion: proposed.previewVersion,
  }))).toMatchObject({ status: 'applied' });
  expect(arm.state.proposals.snapshot().proposals[0]!.state).toBe('accepted');
  const remaining = new Set(arm.engine.geometryReader.listRevisions().map(revision => revision.revisionId));
  expect(revisionIds.some(id => remaining.has(id))).toBe(false);
  expect([...owned].every(id => remaining.has(id))).toBe(true);

  expect(execute(arm, command(arm, 'undo', {}))).toMatchObject({ status: 'applied' });
  const restored = new Set(arm.engine.geometryReader.listRevisions().map(revision => revision.revisionId));
  expect(revisionIds.every(id => restored.has(id))).toBe(true);
}, TIMEOUT);

test('resolveRevisions with an unknown id resolves nothing', async () => {
  const arm = await openCommandEngine(['Alpha beta', 'Second']);
  arm.state.proposals = createProposalRegistry(arm.engine.proposalEngine);
  const version = () => arm.engine.proposalEngine.version();
  execute(arm, command(arm, 'insertText', { text: '!', suggesting: { name: 'Ada', date: '2026-01-01' } }));
  const paragraph = arm.engine.paragraphIdentities().paragraphs[1]!.session!;
  expect(execute(arm, command(arm, 'propose', {
    expectVersion: version(),
    proposals: [{ id: 'one', paragraph, op: 'replaceText', search: 'Second', replaceWith: 'Next', suggest: { author: 'Ada', date: '2026-01-01' } }],
  }))).toMatchObject({ status: 'applied' });
  const proposed = arm.state.proposals.snapshot();
  const owned = new Set(proposed.proposals.flatMap(entry => entry.revisionIds));
  const revisionIds = [...new Set(arm.engine.geometryReader.listRevisions().map(revision => revision.revisionId))]
    .filter(id => !owned.has(id));
  const before = snapshot(arm);
  const revisionsBefore = arm.engine.geometryReader.listRevisions().map(revision => revision.revisionId);

  expect(execute(arm, command(arm, 'resolveRevisions', {
    decision: 'rejected', revisionIds: [...revisionIds, 'missing'], proposalIds: ['one'],
    expectVersion: version(), expectPreviewVersion: proposed.previewVersion,
  }))).toMatchObject({ status: 'refused', reason: 'unknown-revision' });
  expect(execute(arm, command(arm, 'resolveRevisions', {
    decision: 'rejected', revisionIds, proposalIds: ['missing'],
    expectVersion: version(), expectPreviewVersion: proposed.previewVersion,
  }))).toMatchObject({ status: 'refused', reason: 'unknown-proposal' });
  expect(snapshot(arm)).toEqual(before);
  expect(arm.engine.geometryReader.listRevisions().map(revision => revision.revisionId)).toEqual(revisionsBefore);
  expect(arm.state.proposals.snapshot().proposals[0]!.state).toBe('proposed');
}, TIMEOUT);

test('resolveRevisions settles an inserted table row with the other revisions', async () => {
  const bodyXml = '<w:p w14:paraId="00000001"><w:r><w:t>Before</w:t></w:r>' +
    '<w:ins w:id="9" w:author="Ada" w:date="2026-01-01T00:00:00Z"><w:r><w:t> added</w:t></w:r></w:ins></w:p>' +
    '<w:tbl><w:tblGrid><w:gridCol w:w="2400"/></w:tblGrid>' +
    '<w:tr><w:tc><w:p w14:paraId="00000002"><w:r><w:t>Kept</w:t></w:r></w:p></w:tc></w:tr>' +
    '<w:tr><w:trPr><w:ins w:id="7" w:author="Ada" w:date="2026-01-01T00:00:00Z"/></w:trPr>' +
    '<w:tc><w:p w14:paraId="00000003"><w:r><w:t>New row</w:t></w:r></w:p></w:tc></w:tr></w:tbl>' +
    '<w:p w14:paraId="00000004"><w:r><w:t>After</w:t></w:r></w:p>';
  const arm = await openCommandEngine([], { bodyXml });
  const revisions = arm.engine.geometryReader.listRevisions();
  expect(revisions.map(revision => revision.kind).sort()).toEqual(['insertion', 'trIns']);
  const revisionIds = [...new Set(revisions.map(revision => revision.revisionId))];

  expect(execute(arm, command(arm, 'resolveRevisions', {
    decision: 'accepted', revisionIds, expectVersion: arm.engine.proposalEngine.version(),
  }))).toMatchObject({ status: 'applied' });
  expect(arm.engine.geometryReader.listRevisions()).toEqual([]);
  expect(execute(arm, command(arm, 'undo', {}))).toMatchObject({ status: 'applied' });
  expect(arm.engine.geometryReader.listRevisions().map(revision => revision.kind).sort())
    .toEqual(['insertion', 'trIns']);
}, TIMEOUT);

test('a suggesting author on an unsupported kind refuses before anything applies', async () => {
  const arm = await openCommandEngine(['Alpha beta']);
  const suggesting = { name: 'Ada', date: '2026-01-01' };
  const before = snapshot(arm);
  for (const intent of [
    command(arm, 'insertPageBreak', { suggesting }),
    command(arm, 'mergeTableCells', { suggesting }),
    command(arm, 'setTableProperties', { op: 'patch', patch: { justification: 'center' }, suggesting }),
    command(arm, 'moveEmbed', {
      handle: 'image', expectVersion: arm.engine.proposalEngine.version(), suggesting,
      drop: { page: { pageId: '1', pageIndex: 0 }, x: 0, y: 0, frameEpoch: 0, layoutRevision: 0, clickCount: 1, modifiers: { shift: false, alt: false, ctrl: false, meta: false } },
    }),
    command(arm, 'undo', { suggesting } as never),
    command(arm, 'select', { selection: arm.state.selection!, suggesting } as never),
  ]) {
    expect(execute(arm, intent)).toMatchObject({ status: 'refused', reason: 'unsupported-suggesting' });
  }
  expect(snapshot(arm)).toEqual(before);
}, TIMEOUT);
