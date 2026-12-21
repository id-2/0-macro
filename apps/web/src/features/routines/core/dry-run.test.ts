import { describe, expect, it } from 'vitest';
import {
  agentsBesideOtherWork,
  type DryRun,
  draftedKinds,
  draftText,
  dryRunOutcome,
} from './dry-run';
import { agentStep, type StepDraft } from './routine-steps';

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

describe('which routines have no trial', () => {
  const asks = (agentId: string) => agentStep({ kind: 'agent', agentId });
  const code: StepDraft = {
    id: 'code',
    kind: 'code',
    title: 'Count',
    summary: '',
    source: '',
    knobs: [],
  };
  const nested = (bot_id: string) => ({
    subRoutines: [
      {
        id: 'nested',
        name: 'Nested',
        steps: [
          {
            type: 'agent' as const,
            instructions: 'Go',
            agent: { bot_id, version: 1 },
          },
        ],
      },
    ],
  });

  it.each([
    ['one agent', [asks('a'), asks('a')], []],
    ['code and an agent', [code, asks('a')], ['a']],
    [
      'a model and an agent',
      [agentStep({ kind: 'model', model: 'm' }), asks('a')],
      ['a'],
    ],
    ['two agents', [asks('a'), asks('b')], ['a', 'b']],
    ['code alone', [code], []],
  ])('finds the agents that work beside others: %s', (_, steps, found) => {
    expect(agentsBesideOtherWork({ steps })).toEqual(found);
  });

  it('counts sub-routines, whatever they ask', () => {
    expect(
      agentsBesideOtherWork({ steps: [asks('a')], ...nested('a') } as never)
    ).toEqual(['a']);
    expect(
      agentsBesideOtherWork({ steps: [code], ...nested('b') } as never)
    ).toEqual(['b']);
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
