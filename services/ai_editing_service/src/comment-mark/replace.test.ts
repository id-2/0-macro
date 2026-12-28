import { $convertToMarkdownString } from '@lexical/markdown';
import { $getCommentMarkText } from '@rox-one/lexical-core';
import { INTERNAL_TRANSFORMERS } from '@rox-one/lexical-core/transformers';
import {
  $createLineBreakNode,
  $createTabNode,
  $getRoot,
  $isElementNode,
} from 'lexical';
import { describe, expect, it } from 'vitest';
import { edit, read, setup } from '../ai-editing/ai-toolkit/_test-helpers';
import type { LexicalSession } from '../ai-editing/ai-toolkit/session';
import { $addCommentMark } from './anchor';
import { $replaceMarkedText } from './replace';

const MARK = '0199a1b2-0000-7000-8000-000000000001';
const OTHER = '0199a1b2-0000-7000-8000-000000000002';

function marked(markdown: string, quote: string) {
  const { session } = setup(markdown);
  expect(edit(session, () => $addCommentMark(MARK, quote)).ok).toBe(true);
  return session;
}

const text = (session: LexicalSession) =>
  read(session, () => $getRoot().getTextContent());
const markText = (session: LexicalSession, id = MARK) =>
  read(session, () => $getCommentMarkText(id));
const markdown = (session: LexicalSession) =>
  read(session, () => $convertToMarkdownString(INTERNAL_TRANSFORMERS));

describe('$replaceMarkedText', () => {
  it('replaces the marked text and keeps the mark on it', () => {
    const session = marked('The quick brown fox jumps.', 'brown fox');
    const result = edit(session, () =>
      $replaceMarkedText(MARK, 'red vixen', { expected: 'brown fox' })
    );
    expect(result).toEqual({
      ok: true,
      previousText: 'brown fox',
      changed: true,
    });
    expect(text(session)).toBe('The quick red vixen jumps.');
    expect(markText(session)).toBe('red vixen');
  });

  it('leaves text that changed since the edit was suggested', () => {
    const session = marked('The quick brown fox jumps.', 'brown fox');
    edit(session, () =>
      $replaceMarkedText(MARK, 'red fox', { expected: 'brown fox' })
    );
    const second = edit(session, () =>
      $replaceMarkedText(MARK, 'grey fox', { expected: 'brown fox' })
    );
    expect(second).toMatchObject({ ok: false, reason: 'changed' });
    expect(text(session)).toBe('The quick red fox jumps.');
  });

  it('takes a repeated accept as done', () => {
    const session = marked('The quick brown fox jumps.', 'brown fox');
    const accept = () =>
      edit(session, () =>
        $replaceMarkedText(MARK, 'red fox', { expected: 'brown fox' })
      );
    accept();
    expect(accept()).toMatchObject({ ok: true, changed: false });
    expect(text(session)).toBe('The quick red fox jumps.');
  });

  it('keeps formatting outside the part that differs', () => {
    const session = marked(
      'A **bold** and *slanted* word.',
      'bold and slanted'
    );
    edit(session, () => $replaceMarkedText(MARK, 'bold or slanted'));
    expect(text(session)).toBe('A bold or slanted word.');
    expect(markdown(session)).toContain('**bold**');
    expect(markdown(session)).toContain('*slanted*');
  });

  it('replaces across differently formatted text', () => {
    const session = marked(
      'A **bold** and *slanted* word.',
      'bold and slanted'
    );
    edit(session, () => $replaceMarkedText(MARK, 'plain'));
    expect(text(session)).toBe('A plain word.');
    expect(markText(session)).toBe('plain');
  });

  it.each([
    ['at the start', 'very brown fox'],
    ['in the middle', 'brown old fox'],
    ['at the end', 'brown fox cub'],
  ])('inserts %s inside the mark', (_, next) => {
    const session = marked('The quick brown fox jumps.', 'brown fox');
    edit(session, () => $replaceMarkedText(MARK, next));
    expect(text(session)).toBe(`The quick ${next} jumps.`);
    expect(markText(session)).toBe(next);
  });

  it('replaces the whole text once when another comment covers part of it', () => {
    const session = marked('The quick brown fox jumps.', 'quick brown fox');
    edit(session, () => $addCommentMark(OTHER, 'brown'));
    const result = edit(session, () =>
      $replaceMarkedText(MARK, 'slow brown bear', {
        expected: 'quick brown fox',
      })
    );
    expect(result.ok).toBe(true);
    expect(text(session)).toBe('The slow brown bear jumps.');
  });

  it('never cuts a character in half', () => {
    const session = marked('Send 😀 now.', 'Send 😀');
    edit(session, () => $replaceMarkedText(MARK, 'Send 😁'));
    expect(text(session)).toBe('Send 😁 now.');
  });

  it('replaces text over a line break', () => {
    const session = marked('One two', 'One two');
    edit(session, () => {
      const paragraph = $getRoot().getFirstChildOrThrow();
      if (!$isElementNode(paragraph)) throw new Error('no paragraph');
      const node = paragraph.getAllTextNodes()[0];
      const [, tail] = node.splitText(3);
      tail.insertBefore($createLineBreakNode());
    });
    const result = edit(session, () =>
      $replaceMarkedText(MARK, 'One, two', { expected: 'One\n two' })
    );
    expect(result.ok).toBe(true);
    expect(text(session)).toBe('One, two');
  });

  it('refuses to change an embedded item but edits the text beside it', () => {
    const session = marked('Ask Morgan today.', 'Ask Morgan today');
    edit(session, () => {
      const [, name] = $getRoot().getAllTextNodes()[0].splitText(4, 10);
      name.setMode('token');
    });
    const replace = (next: string) =>
      edit(session, () => $replaceMarkedText(MARK, next));
    expect(replace('Ask Robin today')).toMatchObject({
      ok: false,
      reason: 'not_plain',
    });
    expect(text(session)).toBe('Ask Morgan today.');
    expect(replace('Ask Morgan tomorrow').ok).toBe(true);
    expect(text(session)).toBe('Ask Morgan tomorrow.');
  });

  it('refuses to change a tab but edits the text after it', () => {
    const session = marked('one two three', 'one two');
    edit(session, () => {
      const [, space] = $getRoot().getAllTextNodes()[0].splitText(3, 4);
      space.replace($createTabNode());
    });
    for (const dryRun of [true, false])
      expect(
        edit(session, () => $replaceMarkedText(MARK, 'one two', { dryRun }))
      ).toMatchObject({ ok: false, reason: 'not_plain' });
    expect(
      edit(session, () => $replaceMarkedText(MARK, 'one\ttwelve')).ok
    ).toBe(true);
    expect(markText(session)).toBe('one\ttwelve');
  });

  it('refuses text that left the document', () => {
    const { session } = setup('Nothing marked here.');
    expect(
      edit(session, () => $replaceMarkedText(MARK, 'anything'))
    ).toMatchObject({ ok: false, reason: 'missing' });
  });

  it('answers a dry run without changing the document', () => {
    const session = marked('The quick brown fox jumps.', 'brown fox');
    expect(
      edit(session, () => $replaceMarkedText(MARK, 'red fox', { dryRun: true }))
    ).toEqual({ ok: true, previousText: 'brown fox', changed: true });
    expect(text(session)).toBe('The quick brown fox jumps.');
  });
});
