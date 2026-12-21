import { describe, expect, it } from 'vitest';
import {
  matchBots,
  myBots,
  myBotsState,
  myExternalAgents,
  type SavedAgentLike,
} from './my-bots';

const VIEWER = 'macro|ada@example.com';

function agent(
  id: string,
  createdAt: string,
  rest: Omit<Partial<SavedAgentLike>, 'bot'> & {
    owner?: SavedAgentLike['bot']['owner'];
    name?: string;
  } = {}
): SavedAgentLike {
  const { owner, name, ...fields } = rest;
  return {
    bot: {
      id,
      name: name ?? id,
      handle: id,
      created_at: createdAt,
      owner: owner ?? { type: 'user', user_id: VIEWER },
    },
    personal: true,
    ...fields,
  };
}

describe('myBots', () => {
  it('lists the default bot first, then the others in the order they were created', () => {
    const agents = [
      agent('sixth', '2026-12-06T00:00:00Z'),
      agent('second', '2026-12-02T00:00:00Z'),
      agent('given', '2026-12-04T00:00:00Z', { is_default: true }),
      agent('first', '2026-12-01T00:00:00Z'),
      agent('fifth', '2026-12-05T00:00:00Z'),
      agent('third', '2026-12-03T00:00:00Z'),
    ];

    expect(myBots(agents, VIEWER).map((bot) => bot.id)).toEqual([
      'given',
      'first',
      'second',
      'third',
      'fifth',
      'sixth',
    ]);
  });

  it("leaves out coworkers' bots, team agents and agents outside Rox", () => {
    const agents = [
      agent('mine', '2026-12-01T00:00:00Z'),
      agent('theirs', '2026-12-01T00:00:00Z', {
        owner: { type: 'user', user_id: 'macro|bo@example.com' },
      }),
      agent('team', '2026-12-01T00:00:00Z', {
        owner: { type: 'team', team_id: 't1' },
        personal: false,
      }),
      agent('in-cursor', '2026-12-01T00:00:00Z', { personal: false }),
    ];

    expect(myBots(agents, VIEWER).map((bot) => bot.id)).toEqual(['mine']);
    expect(myExternalAgents(agents, VIEWER).map((bot) => bot.id)).toEqual([
      'in-cursor',
    ]);
    expect(myBots(agents, undefined)).toEqual([]);
  });

  it('marks a paused bot, and none when the server does not say', () => {
    const agents = [
      agent('paused', '2026-12-01T00:00:00Z', {
        paused: { at: '2026-12-20T00:00:00Z', by: 'owner' },
      }),
      agent('resumed', '2026-12-02T00:00:00Z', { paused: null }),
      agent('unsaid', '2026-12-03T00:00:00Z'),
    ];

    expect(myBots(agents, VIEWER).map((bot) => bot.paused)).toEqual([
      true,
      false,
      false,
    ]);
  });

  it('finds bots by name or tag, ignoring case', () => {
    const bots = myBots(
      [
        agent('notes', '2026-12-01T00:00:00Z', { name: 'Заметки' }),
        agent('mail', '2026-12-02T00:00:00Z', { name: 'Почта' }),
      ],
      VIEWER
    );

    expect(matchBots(bots, 'замет').map((bot) => bot.id)).toEqual(['notes']);
    expect(matchBots(bots, 'MAIL').map((bot) => bot.id)).toEqual(['mail']);
    expect(matchBots(bots, ' ')).toHaveLength(2);
  });
});

describe('myBotsState', () => {
  it('shows a bot being created until the list has it', () => {
    const noBot = { agents: 'success', botCount: 0 } as const;

    expect(
      myBotsState({
        agents: 'pending',
        botCount: 0,
        defaultBot: { status: 'pending' },
      })
    ).toBe('loading');
    expect(myBotsState({ ...noBot, defaultBot: { status: 'pending' } })).toBe(
      'creating'
    );
    expect(
      myBotsState({
        ...noBot,
        defaultBot: { status: 'success', state: 'creating' },
      })
    ).toBe('creating');
    expect(
      myBotsState({
        agents: 'success',
        botCount: 1,
        defaultBot: { status: 'success', state: 'creating' },
      })
    ).toBe('list');
  });

  it('is empty for someone who deleted their bots, and failed when a read fails', () => {
    expect(
      myBotsState({
        agents: 'success',
        botCount: 0,
        defaultBot: { status: 'success', state: 'ready' },
      })
    ).toBe('empty');
    expect(
      myBotsState({
        agents: 'success',
        botCount: 0,
        defaultBot: { status: 'error' },
      })
    ).toBe('failed');
    expect(
      myBotsState({
        agents: 'error',
        botCount: 0,
        defaultBot: { status: 'pending' },
      })
    ).toBe('failed');
  });
});
