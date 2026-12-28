import type { EmailEntity } from '@entity/types/entity';
import { describe, expect, it } from 'vitest';
import {
  isIncoming,
  lettersToAnswer,
  mailBrief,
  mailConnection,
  mailRow,
} from './mail-widget';

const letter = (
  id: string,
  over: Partial<EmailEntity> = {},
  focus: Partial<NonNullable<EmailEntity['focus']>> = {}
): EmailEntity => ({
  type: 'email',
  id,
  name: `Letter ${id}`,
  ownerId: 'owner',
  isRead: false,
  isDraft: false,
  isImportant: false,
  done: false,
  linkId: 'mine',
  focus: {
    category: 'KNOWN',
    importance: 50,
    needsReply: false,
    needsFollowUp: false,
    importanceTrend: 'FLAT',
    ...focus,
  },
  ...over,
});

it('tells no inbox, an expired one and a working one apart', () => {
  expect(mailConnection([])).toBe('not_connected');
  expect(mailConnection([{ needs_reauth: true }])).toBe('expired');
  expect(
    mailConnection([{ needs_reauth: true }, { needs_reauth: false }])
  ).toBe('connected');
});

it('leaves out letters done a moment ago, drafts and threads only sent', () => {
  const letters = [
    letter('in'),
    letter('done', { done: true }),
    letter('draft', { isDraft: true }),
    letter('sent', { hasReceivedMail: false }),
  ];
  expect(letters.filter(isIncoming).map(({ id }) => id)).toEqual(['in']);
});

describe('the brief', () => {
  const focus = [
    letter('reply', {}, { needsReply: true, dueOn: '2026-12-28' }),
    letter('late', {}, { needsReply: true, dueOn: '2026-12-01' }),
    letter('waiting', {}, { needsFollowUp: true, dueOn: '2026-12-29' }),
    letter('answered', { done: true }, { needsReply: true }),
  ];

  it('counts each open letter and lists the same ones to answer', () => {
    expect(mailBrief(focus, '2026-12-28')).toEqual({
      needsReply: 2,
      awaiting: 1,
      due: 2,
    });
    expect(lettersToAnswer(focus).map(({ id }) => id)).toEqual([
      'reply',
      'late',
    ]);
  });
});

it('calls a letter own only in an inbox the person owns', () => {
  const own = ['mine'];
  expect(mailRow(letter('a'), own).own).toBe(true);
  expect(mailRow(letter('b', { linkId: 'shared' }), own).own).toBe(false);
  expect(mailRow(letter('c', { linkId: undefined }), own).own).toBe(false);
});
