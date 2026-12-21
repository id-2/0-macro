import { describe, expect, it } from 'vitest';
import { type DryRun, draftedKinds, draftText, dryRunOutcome } from './dry-run';

const run: DryRun = {
  runId: 'run',
  state: 'finished',
  byPerson: true,
  current: true,
  drafts: [],
};

describe('what a trial says about its routine', () => {
  it('lets the routine be turned on only when its owner tried it as it is', () => {
    expect(dryRunOutcome(run)).toBe('ready');
    expect(dryRunOutcome({ ...run, byPerson: false })).toBe('agents');
    expect(dryRunOutcome({ ...run, state: 'failed' })).toBe('failed');
    expect(dryRunOutcome({ ...run, state: 'running' })).toBe('running');
  });

  it('is about what the routine did then once it changed', () => {
    for (const state of ['finished', 'failed'] as const)
      expect(dryRunOutcome({ ...run, state, current: false })).toBe('outdated');
  });
});

describe('what a trial drafted', () => {
  it('lists each type of action once with everyone it reaches', () => {
    const email = { type: 'send_email', summary: 'Send email' };
    expect(
      draftedKinds([
        { ...email, recipients: ['ada@example.com'] },
        { summary: 'Do something', recipients: [] },
        { ...email, recipients: ['bea@example.com', 'ada@example.com'] },
      ])
    ).toEqual([
      {
        type: 'send_email',
        recipients: ['ada@example.com', 'bea@example.com'],
      },
      { type: undefined, recipients: [] },
    ]);
  });
});

describe('the words of a draft', () => {
  it('finds them in a tool call and in a request’s body', () => {
    expect(draftText({ to: ['ada'], body: 'Hi Ada' })).toBe('Hi Ada');
    expect(
      draftText({
        method: 'POST',
        path: '/email/messages',
        body: { message: { subject: 'Report', text: 'All good.' } },
      })
    ).toBe('All good.');
  });

  it('has none for a draft that is not made of words', () => {
    expect(draftText({ method: 'POST', body: { user_ids: [1] } })).toBe(
      undefined
    );
    expect(draftText({ content: '  ' })).toBe(undefined);
    expect(draftText(null)).toBe(undefined);
  });
});
