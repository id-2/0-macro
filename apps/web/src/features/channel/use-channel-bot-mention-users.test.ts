import { CURSOR_BOT_ID } from '@core/constant/cursorAgent';
import type { Agent } from '@service-storage/generated/schemas/agent';
import type { Bot } from '@service-storage/generated/schemas/bot';
import type { ChannelBot } from '@service-storage/generated/schemas/channelBot';
import { createRoot, createSignal } from 'solid-js';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  availableBotMentionUsers,
  useMessageBotMentionUsers,
} from './use-channel-bot-mention-users';

const flags = vi.hoisted(() => ({ cursor: (): boolean => false }));
const offline = vi.hoisted(() => ({ ids: new Set<string>() }));
const channel = vi.hoisted(() => ({ bots: [] as unknown[] }));
vi.mock('@core/constant/featureFlags', () => ({
  enableCursorAgents: { key: 'enable-cursor-agents-v2' },
}));
vi.mock('@app/lib/analytics/posthog', () => ({
  useFeatureFlag: () => () => ({ enabled: flags.cursor() }),
}));

vi.mock('@queries/channel/channel-bots', () => ({
  useChannelBotsQuery: () => ({ isSuccess: true, data: channel.bots }),
}));
vi.mock('@core/context/user', () => ({ useUserId: () => () => 'macro|me' }));
vi.mock('@queries/agents/agents', () => ({
  useAgentsQuery: () => ({
    isSuccess: true,
    data: [
      agent('codex-agent', 'Codex', 'all', 'codex-cloud'),
      agent(CURSOR_BOT_ID, 'Cursor', 'all', 'cursor'),
    ],
  }),
}));
vi.mock('@queries/agents/offline-runtimes', () => ({
  useOfflineAgentBotIds: () => () => offline.ids,
}));

const timestamp = '2026-08-27T12:00:00Z';

function bot(id: string, name: string, avatarUrl?: string): Bot {
  return {
    id,
    kind: 'owned',
    name,
    handle: name.toLowerCase().replaceAll(' ', '-'),
    has_agent: true,
    avatar_url: avatarUrl,
    created_at: timestamp,
    updated_at: timestamp,
  };
}

function inChannel(one: Bot, personal = false): ChannelBot {
  return { ...one, personal };
}

function agent(
  id: string,
  name: string,
  channelScope: Agent['channel_scope'],
  harness = 'in-memory'
): Agent {
  return {
    bot: bot(id, name),
    channel_ids: channelScope === 'all' ? [] : ['channel-1'],
    channel_scope: channelScope,
    default_model: 'model',
    harness,
    instructions: '',
    is_coding: harness !== 'in-memory',
    mcp: { scope: 'owner_connections' },
  };
}

describe('availableBotMentionUsers', () => {
  beforeEach(() => {
    flags.cursor = () => false;
    offline.ids = new Set<string>();
    channel.bots = [];
  });

  it("does not offer another person's personal bot from the channel", () => {
    const ownedBy = (user_id: string, id: string): Bot => ({
      ...bot(id, id),
      owner: { type: 'user', user_id },
    });
    channel.bots = [
      inChannel(ownedBy('macro|me', 'mine'), true),
      inChannel(ownedBy('macro|other', 'theirs'), true),
      inChannel(ownedBy('macro|other', 'their-computer')),
    ];
    createRoot((dispose) => {
      const users = useMessageBotMentionUsers(() => ({
        type: 'channel' as const,
        id: 'channel-1',
      }));
      expect(users().map((user) => user.id)).toEqual([
        'bot|mine',
        'bot|their-computer',
        'bot|codex-agent',
      ]);
      dispose();
    });
  });

  it('marks an agent whose runtime is offline', () => {
    createRoot((dispose) => {
      flags.cursor = () => true;
      offline.ids = new Set(['codex-agent']);
      const users = useMessageBotMentionUsers(() => ({
        type: 'channel',
        id: 'channel-1',
      }));
      expect(
        users().find((user) => user.id === 'bot|codex-agent')?.offline
      ).toBe(true);
      expect(
        users().find((user) => user.id === `bot|${CURSOR_BOT_ID}`)?.offline
      ).toBeUndefined();
      dispose();
    });
  });

  it('updates Cursor mention visibility when the rollout changes', () => {
    createRoot((dispose) => {
      const [enabled, setEnabled] = createSignal(false);
      flags.cursor = enabled;
      const users = useMessageBotMentionUsers(() => ({
        type: 'channel' as const,
        id: 'channel-1',
      }));
      expect(users().map((user) => user.id)).toEqual(['bot|codex-agent']);
      setEnabled(true);
      expect(users().map((user) => user.id)).toEqual([
        'bot|codex-agent',
        `bot|${CURSOR_BOT_ID}`,
      ]);
      setEnabled(false);
      expect(users().map((user) => user.id)).toEqual(['bot|codex-agent']);
      dispose();
    });
  });

  it('gates built-in Cursor while preserving custom agents regardless of harness', () => {
    const global = agent('global-cursor', 'Global Cursor', 'all', 'cursor');
    const installed = agent(
      'installed-cursor',
      'Installed Cursor',
      'selected',
      'cursor'
    );
    const codex = agent('codex', 'Codex', 'all', 'codex-cloud');
    expect(
      availableBotMentionUsers(
        [inChannel(bot(CURSOR_BOT_ID, 'Cursor')), inChannel(installed.bot)],
        [global, installed, codex],
        false
      ).map((user) => user.id)
    ).toEqual(['bot|installed-cursor', 'bot|global-cursor', 'bot|codex']);
  });
  it('hides the built-in Cursor bot before agent metadata is available', () => {
    expect(
      availableBotMentionUsers(
        [
          inChannel(bot(CURSOR_BOT_ID, 'Cursor')),
          inChannel(bot('custom', 'Custom agent')),
        ],
        [],
        false
      ).map((user) => user.id)
    ).toEqual(['bot|custom']);
  });
  it('offers Codex from the mention query without requiring account setup', () => {
    createRoot((dispose) => {
      expect(
        useMessageBotMentionUsers(() => ({
          type: 'channel' as const,
          id: 'channel-1',
        }))().map((user) => user.id)
      ).toEqual(['bot|codex-agent']);
      dispose();
    });
  });
  it.each(['cursor', 'codex-cloud'])(
    'offers global and installed %s agents before connection',
    (harness) => {
      const global = agent('global', 'Global', 'all', harness);
      const installed = agent('installed', 'Installed', 'selected', harness);
      expect(
        availableBotMentionUsers(
          [inChannel(installed.bot)],
          [global, installed],
          true
        ).map((user) => user.id)
      ).toEqual(['bot|installed', 'bot|global']);
    }
  );
  it('adds all-channel agents without adding selected agents from other channels', () => {
    expect(
      availableBotMentionUsers(
        [inChannel(bot('installed', 'Installed'))],
        [
          agent('global', 'Global', 'all'),
          agent('selected', 'Selected', 'selected'),
        ],
        true
      ).map((user) => user.id)
    ).toEqual(['bot|installed', 'bot|global']);
  });

  it('deduplicates an agent that is also an installed channel bot', () => {
    expect(
      availableBotMentionUsers(
        [inChannel(bot('global', 'Global'))],
        [agent('global', 'Global', 'all')],
        true
      )
    ).toHaveLength(1);
  });

  it('preserves the agent avatar for the mention menu', () => {
    const avatarUrl = 'https://example.com/global-agent.png';

    expect(
      availableBotMentionUsers(
        [],
        [
          {
            ...agent('global', 'Global', 'all'),
            bot: bot('global', 'Global', avatarUrl),
          },
        ],
        true
      )
    ).toEqual([
      {
        id: 'bot|global',
        name: 'Global',
        email: 'Global',
        photoUrl: avatarUrl,
      },
    ]);
  });

  it('offers a global Cursor agent before Cursor is connected', () => {
    const cursorAgent = agent('cursor-agent', 'Cursor agent', 'all', 'cursor');

    expect(availableBotMentionUsers([], [cursorAgent], true)).toHaveLength(1);
  });

  it.each(['document', 'initiative', 'crm_company', 'crm_contact'] as const)(
    'includes channel-selected agents on a %s discussion surface',
    (surface) => {
      const selected = agent('doc-only', 'Doc only', 'selected');
      expect(
        availableBotMentionUsers([], [selected], true, 'channel').map(
          (u) => u.id
        )
      ).toEqual([]);
      expect(
        availableBotMentionUsers([], [selected], true, surface).map((u) => u.id)
      ).toEqual(['bot|doc-only']);
    }
  );

  it('offers owned and team agents in calls regardless of channel scope', () => {
    const owned = agent('owned-agent', 'Owned agent', 'selected');
    const team = agent('team-agent', 'Team agent', 'all');
    expect(
      availableBotMentionUsers([], [owned, team], true, 'call').map(
        (user) => user.id
      )
    ).toEqual(['bot|owned-agent', 'bot|team-agent']);
  });
});
