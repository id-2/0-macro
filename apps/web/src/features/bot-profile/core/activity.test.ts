import { describe, expect, it } from 'vitest';
import {
  type ActionRequest,
  contentRows,
  type ExternalAction,
  groupWork,
  reachOf,
  timeLeft,
  type WorkSession,
  withNames,
} from './activity';

function session(
  id: string,
  state: WorkSession['state'],
  updatedAt: string
): WorkSession {
  return { id, title: id, state, scheduled: false, updatedAt };
}

function action(id: string, sessionId: string): ExternalAction {
  return {
    id,
    sessionId,
    summary: `Send ${id}`,
    outcome: 'executed',
    createdAt: '2026-12-21T10:00:00Z',
  };
}

const REQUEST: ActionRequest = {
  id: 'request',
  sessionId: 'asking',
  summary: 'Send email',
  recipients: [],
  content: {},
  status: 'pending',
  createdAt: '2026-12-21T10:00:00Z',
  expiresAt: '2026-12-22T10:00:00Z',
};

describe('groupWork', () => {
  it('shows a pending request only once while the session list catches up', () => {
    const work = groupWork({
      sessions: [session('asking', 'running', REQUEST.createdAt)],
      requests: [REQUEST],
      actions: [],
    });
    expect(work).toEqual({ waiting: [], running: [], finished: [] });
  });

  it('uses the newest action for a missing session regardless of page order', () => {
    const latest = {
      ...action('b', 'gone'),
      createdAt: '2026-12-22T00:00:00Z',
    };
    const older = action('a', 'gone');
    for (const actions of [
      [older, latest],
      [latest, older],
    ]) {
      const work = groupWork({ sessions: [], requests: [], actions });
      expect(work.finished.map((item) => item.title)).toEqual([latest.summary]);
    }
  });

  it('sorts work by what the owner has to do about it, newest first', () => {
    const work = groupWork({
      sessions: [
        session('old', 'finished', '2026-12-19T10:00:00Z'),
        session('broken', 'failed', '2026-12-20T10:00:00Z'),
        session('now', 'running', '2026-12-21T10:00:00Z'),
        session('question', 'waiting', '2026-12-21T09:00:00Z'),
      ],
      requests: [],
      actions: [],
    });

    expect(work.waiting.map((item) => item.id)).toEqual(['question']);
    expect(work.running.map((item) => item.id)).toEqual(['now']);
    expect(work.finished.map((item) => item.id)).toEqual(['broken', 'old']);
  });

  it('lists a session once when its request already waits for an answer', () => {
    const work = groupWork({
      sessions: [session('asking', 'waiting', '2026-12-21T10:00:00Z')],
      requests: [REQUEST],
      actions: [],
    });

    expect(work.waiting).toEqual([]);
  });

  it('keeps what was sent from a session that is not listed', () => {
    const work = groupWork({
      sessions: [session('listed', 'finished', '2026-12-19T10:00:00Z')],
      requests: [],
      actions: [
        action('a', 'gone'),
        action('b', 'gone'),
        action('c', 'listed'),
      ],
    });

    expect(
      work.finished.map((item) => [item.id, item.actions.map(({ id }) => id)])
    ).toEqual([
      ['gone', ['a', 'b']],
      ['listed', ['c']],
    ]);
  });
});

describe('withNames', () => {
  const names = {
    recipient: (recipient: string) =>
      recipient === 'channel:c1' ? '#general' : 'a channel',
    channel: (id: string) => (id === 'c1' ? '#general' : undefined),
  };
  const asked = (recipient: string, content: Record<string, unknown>) =>
    withNames({ ...REQUEST, recipients: [recipient], content }, names);

  it('names the channel a message goes to, wherever its id stands', () => {
    const shown = asked('channel:c1', {
      channel_id: 'C1',
      body: { channel_ids: ['c1'], text: 'See c1' },
    });

    expect(shown.recipients).toEqual(['#general']);
    expect(shown.content).toEqual({
      channel_id: '#general',
      body: { channel_ids: ['#general'], text: 'See c1' },
    });
  });

  it('keeps the id of a channel it has no name for', () => {
    const shown = asked('channel:c2', { channel_id: 'c2' });

    expect(shown.recipients).toEqual(['a channel']);
    expect(shown.content).toEqual({ channel_id: 'c2' });
  });
});

it('tells the websites an action opens from whom it reaches', () => {
  expect(
    reachOf(['ada@example.com', 'web:news.example.com'], (one) => `<${one}>`)
  ).toEqual({ recipients: ['<ada@example.com>'], sites: ['news.example.com'] });
});

describe('timeLeft', () => {
  const now = Date.parse('2026-12-21T10:00:00Z');

  it.each([
    ['2026-12-22T09:59:00Z', { value: 23, unit: 'hour' }],
    ['2026-12-21T10:59:30Z', { value: 59, unit: 'minute' }],
    ['2026-12-21T10:00:10Z', { value: 1, unit: 'minute' }],
    ['2026-12-21T10:00:00Z', undefined],
    ['not a date', undefined],
  ])('reads %s', (expiresAt, left) => {
    expect(timeLeft(expiresAt, now)).toEqual(left);
  });
});

it('leaves nothing of an action out of what the owner reads', () => {
  expect(
    contentRows({
      method: 'POST',
      body: {
        to: ['a@example.com', 'b@example.com'],
        text: 'Hi',
        draft: false,
        parts: [{ kind: 'file' }],
        headers: {},
      },
      query: null,
    })
  ).toEqual([
    { path: ['method'], text: 'POST' },
    { path: ['body', 'to'], text: 'a@example.com\nb@example.com' },
    { path: ['body', 'text'], text: 'Hi' },
    { path: ['body', 'draft'], text: 'false' },
    { path: ['body', 'parts'], text: '[\n  {\n    "kind": "file"\n  }\n]' },
    { path: ['body', 'headers'], text: '{}' },
    { path: ['query'], text: 'null' },
  ]);
});
