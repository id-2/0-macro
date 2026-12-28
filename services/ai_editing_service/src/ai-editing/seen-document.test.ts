import { describe, expect, it } from 'vitest';
import {
  createEditingSession,
  type LexicalSession,
  loadMarkdown,
} from './ai-toolkit';
import { Doc } from './doc';
import type { DocumentOp } from './editor';
import { recordingAwareness } from './queue/_testUtils';
import { runEditorCode } from './runtime';
import { SeenDocument } from './seen-document';
import { serializeWithXml } from './utils';

function setup(markdown: string) {
  const session = createEditingSession();
  loadMarkdown(session, markdown);
  const doc = new Doc(session);
  const seen = SeenDocument.of(session);
  /** What `runCode` does with these ops for a writer that read `by`. */
  const write = (by: SeenDocument, ...ops: DocumentOp[]) =>
    runEditorCode({
      session,
      doc,
      code: '',
      seen: by,
      typingAnimations: false,
      runner: () => ops,
      awarenessSource: recordingAwareness().source as never,
    });
  return { session, doc, seen, write };
}

const ids = (session: LexicalSession, tag: string) =>
  [
    ...serializeWithXml(session).matchAll(
      new RegExp(`<${tag}\\b[^>]*\\bid="([^"]+)"`, 'g')
    ),
  ].map((match) => match[1]!);

describe('SeenDocument', () => {
  it('refuses to rewrite or remove a block someone else changed, once', async () => {
    const { session, doc, seen, write } = setup('First.\n\nSecond.');
    const [first, second] = ids(session, 'p') as [string, string];
    doc.apply({ kind: 'appendText', node: first, text: ' Theirs.' });

    const refused = await write(
      seen,
      { kind: 'setText', node: second, text: 'Mine.' },
      { kind: 'removeNode', node: first }
    );
    expect(refused).toMatch(/^error: someone else changed this/);
    expect(refused).toContain('First. Theirs.');
    // The other op of the same call waits too, so a retry cannot repeat it.
    expect(serializeWithXml(session)).toContain('Second.');

    expect(await write(seen, { kind: 'removeNode', node: first })).toMatch(
      /^ok/
    );
  });

  it('lets a writer rewrite what this edit wrote', async () => {
    const { session, seen, write } = setup('First.');
    const [first] = ids(session, 'p') as [string];
    const other = seen.forWriter();
    await write(seen, { kind: 'setText', node: first, text: 'One.' });
    expect(
      await write(other, { kind: 'setText', node: first, text: 'Two.' })
    ).toMatch(/^ok/);
  });

  it('keeps a writer to the version its instruction was written for', async () => {
    const { session, doc, seen, write } = setup('First.');
    const [first] = ids(session, 'p') as [string];
    const early = seen.forWriter();
    doc.apply({ kind: 'appendText', node: first, text: ' Theirs.' });
    seen.refresh();

    const op: DocumentOp = { kind: 'setText', node: first, text: 'Mine.' };
    expect(await write(early, op)).toMatch(/^error/);
    expect(await write(seen.forWriter(), op)).toMatch(/^ok/);
  });

  it('counts a re-read as read', async () => {
    const { session, doc, seen, write } = setup('First.');
    const [first] = ids(session, 'p') as [string];
    doc.apply({ kind: 'appendText', node: first, text: ' Theirs.' });
    seen.refreshOwn();
    expect(
      await write(seen, { kind: 'setText', node: first, text: 'Mine.' })
    ).toMatch(/^ok/);
  });

  it('does not stop ops that find their text or only add', async () => {
    const { session, doc, seen, write } = setup('First.');
    const [first] = ids(session, 'p') as [string];
    doc.apply({ kind: 'appendText', node: first, text: ' Theirs.' });
    expect(
      await write(
        seen,
        {
          kind: 'replaceText',
          node: first,
          find: 'First',
          to: '1st',
          scope: { kind: 'all' },
        },
        { kind: 'appendText', node: first, text: ' Mine.' }
      )
    ).toMatch(/^ok/);
    expect(serializeWithXml(session)).toContain('1st. Theirs. Mine.');
  });

  describe('in a table', () => {
    function setupTable() {
      const { session, doc, write } = setup('First.');
      doc.apply({
        kind: 'insertNode',
        ref: 'table',
        spec: {
          block: 'table',
          rows: [
            ['A', 'B'],
            ['1', '2'],
            ['3', '4'],
          ],
        },
        at: { appendToRoot: true },
      });
      return { session, doc, write, seen: SeenDocument.of(session) };
    }
    const cell = (node: string, row: number, text: string): DocumentOp => ({
      kind: 'setCell',
      table: node,
      row,
      col: 0,
      text,
    });

    it('lets two writers fill different cells, but not the same one', async () => {
      const { session, doc, seen, write } = setupTable();
      const [node] = ids(session, 'table') as [string];
      doc.apply(cell(node, 1, 'theirs'));
      expect(await write(seen, cell(node, 2, 'mine'))).toMatch(/^ok/);
      // Its own write to the table does not make it have read theirs.
      expect(await write(seen, { kind: 'removeNode', node })).toMatch(/^error/);
      expect(await write(seen, cell(node, 1, 'mine'))).toMatch(/^error/);
    });

    it('refuses a row number that now means another row', async () => {
      const { session, doc, seen, write } = setupTable();
      const [node] = ids(session, 'table') as [string];
      doc.apply({ kind: 'removeRow', table: node, row: 1 });
      expect(await write(seen, cell(node, 1, 'mine'))).toMatch(/^error/);
    });
  });
});
