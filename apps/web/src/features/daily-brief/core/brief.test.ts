import { describe, expect, it } from 'vitest';
import {
  agentReason,
  type BriefItem,
  type BriefReason,
  type BriefSection,
  callReason,
  channelReason,
  composeBrief,
  mailReason,
  meetingReason,
  newsSince,
  taskReason,
} from './brief';

const item = (id: string, reason: BriefReason, at?: string): BriefItem => ({
  id,
  source: 'tasks',
  title: id,
  reason,
  at,
  open: () => {},
});

const section = (change: Partial<BriefSection>): BriefSection => ({
  source: 'tasks',
  status: 'ready',
  items: [],
  hasMore: false,
  fetching: false,
  stale: false,
  retry: () => {},
  ...change,
});

const updates = (count: number) =>
  Array.from({ length: count }, (_, index) =>
    item(`doc-${index}`, { kind: 'updated' })
  );

describe('composeBrief', () => {
  it('puts what waits for the person first and lists it once', () => {
    const brief = composeBrief([
      section({
        items: [
          item('news', { kind: 'updated' }),
          item('today', { kind: 'due_today', dueAt: '2026-12-28T12:00:00Z' }),
        ],
      }),
      section({
        source: 'mail',
        items: [
          item('reply', { kind: 'reply' }),
          item('late', { kind: 'overdue', dueAt: '2026-12-20', days: 8 }),
        ],
      }),
    ]);

    expect(brief.actions.map(({ id }) => id)).toEqual([
      'late',
      'today',
      'reply',
    ]);
    expect(
      brief.groups.map(({ source, items }) => [source, items.length])
    ).toEqual([['tasks', 1]]);
  });

  it('keeps the actions past the limit under their source', () => {
    const brief = composeBrief([
      section({
        items: Array.from({ length: 7 }, (_, index) =>
          item(`${index}`, { kind: 'reply' }, `2026-12-2${index}T00:00:00Z`)
        ),
      }),
    ]);

    expect(brief.actionCount).toBe(7);
    expect(brief.actions.map(({ id }) => id)).toEqual([
      '6',
      '5',
      '4',
      '3',
      '2',
    ]);
    expect(brief.groups[0]?.items.map(({ id }) => id)).toEqual(['1', '0']);
  });

  it('says how much of a source is not listed', () => {
    const [group] = composeBrief([
      section({ items: updates(8), hasMore: true }),
    ]).groups;

    expect(group?.items).toHaveLength(5);
    expect(group).toMatchObject({ more: 3, hasMore: true });
  });

  it('never takes a source that did not answer for an empty one', () => {
    const brief = composeBrief([
      section({ source: 'tasks' }),
      section({ source: 'mail', status: 'error' }),
      section({ source: 'meetings', status: 'not_connected' }),
      section({ source: 'crm', status: 'no_access' }),
      section({ source: 'calls', status: 'loading' }),
    ]);

    expect(brief.quiet).toEqual(['tasks']);
    expect(brief.failed.map(({ source }) => source)).toEqual(['mail']);
    expect(brief.notConnected).toEqual(['meetings']);
    expect(brief.noAccess).toEqual(['crm']);
    expect(brief.loading).toBe(true);
  });

  it('lists nothing of a source that refused the person', () => {
    const brief = composeBrief([
      section({ status: 'no_access', items: [item('x', { kind: 'reply' })] }),
    ]);
    expect(brief.actions).toEqual([]);
    expect(brief.groups).toEqual([]);
  });

  it('is complete only when every connected source answered just now', () => {
    const isComplete = (...sections: BriefSection[]) =>
      composeBrief(sections).complete;
    const quiet = section({});

    expect(isComplete(quiet, section({ status: 'not_connected' }))).toBe(true);
    expect(isComplete(quiet, section({ stale: true }))).toBe(false);
    for (const status of ['error', 'no_access', 'loading'] as const) {
      expect(isComplete(quiet, section({ status }))).toBe(false);
    }
  });

  it('does not call a source quiet when refreshing it failed', () => {
    const brief = composeBrief([
      section({ source: 'mail', stale: true }),
      section({ source: 'tasks', stale: true, items: updates(1) }),
    ]);
    expect(brief.quiet).toEqual([]);
    expect(brief.outdated.map(({ source }) => source)).toEqual([
      'mail',
      'tasks',
    ]);
  });
});

describe('reasons', () => {
  // A Monday.
  const now = new Date(2026, 11, 28, 10, 0);

  it.each([
    [new Date(2026, 11, 26, 23), { kind: 'overdue', days: 2 }],
    [new Date(2026, 11, 28, 1), { kind: 'due_today' }],
    [new Date(2026, 11, 31, 23), { kind: 'due_soon' }],
  ])('counts a due date of %s by calendar days', (due, expected) => {
    expect(taskReason(due.toISOString(), now)).toMatchObject(expected);
  });

  it('leaves out tasks due later, without a date, or with a broken one', () => {
    const later = new Date(2027, 0, 1).toISOString();
    expect(taskReason(later, now)).toBeUndefined();
    expect(taskReason(undefined, now)).toBeUndefined();
    expect(taskReason('soon', now)).toBeUndefined();
  });

  it('reads news since the last working day', () => {
    expect(newsSince(now)).toEqual(new Date(2026, 11, 25));
    expect(newsSince(new Date(2026, 11, 30, 9))).toEqual(
      new Date(2026, 11, 29)
    );
  });

  const event = (start: Date, end: Date, awaitsAnswer = false) => ({
    start: start.toISOString(),
    end: end.toISOString(),
    allDay: false,
    awaitsAnswer,
  });

  it('lists a meeting until it is over, and only on its day', () => {
    const running = event(
      new Date(2026, 11, 28, 9),
      new Date(2026, 11, 28, 11)
    );
    const over = event(new Date(2026, 11, 28, 8), new Date(2026, 11, 28, 9));
    const tomorrow = event(
      new Date(2026, 11, 29, 9),
      new Date(2026, 11, 29, 10)
    );

    expect(meetingReason(running, now)?.kind).toBe('meeting');
    expect(meetingReason(over, now)).toBeUndefined();
    expect(meetingReason(tomorrow, now)).toBeUndefined();
  });

  it('asks for an answer to an invitation days ahead', () => {
    const start = new Date(2027, 0, 2, 9);
    const end = new Date(2027, 0, 2, 10);
    expect(meetingReason(event(start, end, true), now)?.kind).toBe(
      'invitation'
    );
  });

  it('lists a whole-day event on its own day', () => {
    const day = (start: string, end: string) =>
      meetingReason({ start, end, allDay: true, awaitsAnswer: false }, now);
    expect(day('2026-12-28', '2026-12-29')?.kind).toBe('meeting');
    expect(day('2026-12-27', '2026-12-28')).toBeUndefined();
  });

  it('prefers a reply over a reminder over unread mail', () => {
    const mail = { needsReply: false, needsFollowUp: false, isRead: false };
    expect(mailReason({ ...mail, needsReply: true })?.kind).toBe('reply');
    expect(mailReason({ ...mail, needsFollowUp: true })?.kind).toBe(
      'follow_up'
    );
    expect(mailReason(mail)?.kind).toBe('important');
    expect(mailReason({ ...mail, isRead: true })).toBeUndefined();
  });

  it('tells why a channel has news', () => {
    const channel = { isDirect: false, mentions: [], messages: [] };
    expect(channelReason({ ...channel, mentions: ['unseen'] })?.kind).toBe(
      'mention'
    );
    expect(channelReason({ ...channel, messages: ['unseen'] })?.kind).toBe(
      'unread'
    );
    expect(
      channelReason({ isDirect: true, mentions: [], messages: ['unseen'] })
        ?.kind
    ).toBe('direct_message');
    expect(channelReason(channel)?.kind).toBe('thread');
    expect(channelReason({ ...channel, messages: ['seen'] })).toBeUndefined();
  });

  it('forgets old agent sessions and calls, but not a waiting agent', () => {
    const since = newsSince(now);
    const old = new Date(2026, 11, 1).toISOString();
    const recent = now.toISOString();

    expect(
      agentReason({ state: 'waiting', failed: false, updatedAt: old }, since)
        ?.kind
    ).toBe('agent_waiting');
    expect(
      agentReason({ state: 'dormant', failed: false, updatedAt: old }, since)
    ).toBeUndefined();
    expect(
      agentReason({ state: 'dormant', failed: true, updatedAt: recent }, since)
        ?.kind
    ).toBe('agent_failed');
    expect(
      callReason({ missed: true, isActive: false, updatedAt: recent }, since)
        ?.kind
    ).toBe('missed_call');
    expect(
      callReason({ missed: true, isActive: false, updatedAt: old }, since)
    ).toBeUndefined();
  });
});
