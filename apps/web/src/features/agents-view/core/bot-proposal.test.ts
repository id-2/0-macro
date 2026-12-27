import { describe, expect, it } from 'vitest';
import { type BotProposal, currentRows, proposalRows } from './bot-proposal';

function proposal(
  change: BotProposal['change'],
  previous?: BotProposal['previous']
): BotProposal {
  return { id: 'proposal', bot_id: 'bot', change, previous };
}

describe('proposalRows', () => {
  it('pairs each changed part with what it replaces, and leaves out the rest', () => {
    const rows = proposalRows(
      proposal(
        {
          kind: 'edit_bot',
          name: null,
          instructions: 'Sort my mail.',
          channels: { channel_scope: 'selected', channel_ids: ['a', 'b'] },
          auto_accept_permissions: true,
        },
        {
          instructions: '',
          channels: { channel_scope: 'all', channel_ids: [] },
          auto_accept_permissions: false,
        }
      )
    );

    expect(rows).toEqual([
      {
        field: 'instructions',
        before: { type: 'text', text: '' },
        after: { type: 'text', text: 'Sort my mail.' },
      },
      {
        field: 'channels',
        before: { type: 'channels', count: 'all' },
        after: { type: 'channels', count: 2 },
      },
      {
        field: 'permissions',
        before: { type: 'flag', on: false },
        after: { type: 'flag', on: true },
      },
    ]);
  });

  it('shows what a new bot would be, replacing nothing', () => {
    const rows = proposalRows(
      proposal({
        kind: 'create_bot',
        name: 'Почта',
        handle: 'mail',
        mcp: { scope: 'selected', servers: [{ server_name: 'Linear' }] },
        is_coding: false,
      })
    );

    expect(rows).toEqual([
      {
        field: 'name',
        before: undefined,
        after: { type: 'text', text: 'Почта' },
      },
      {
        field: 'handle',
        before: undefined,
        after: { type: 'text', text: '@mail' },
      },
      {
        field: 'apps',
        before: undefined,
        after: { type: 'apps', names: ['Linear'] },
      },
      {
        field: 'coding',
        before: undefined,
        after: { type: 'flag', on: false },
      },
    ]);
  });

  it('has no rows for a change that is not to the bot itself', () => {
    expect(
      proposalRows(proposal({ kind: 'enable_skill', skill_id: 'skill' }))
    ).toEqual([]);
  });
});

it('lists what an outdated proposal would now overwrite', () => {
  expect(currentRows({ instructions: 'Mine.' })).toEqual([
    { field: 'instructions', after: { type: 'text', text: 'Mine.' } },
  ]);
});
