/** The apps a bot may use: all its owner connected, or exactly these. */
export type BotApps =
  | { scope: 'owner_connections' }
  | { scope: 'selected'; servers: BotApp[] };

export type BotApp = { app_slug: string; server_name: string };

/** Where a bot can be mentioned. */
export type BotReach = { scope: 'all' | 'selected'; channelIds: string[] };

/** A saved agent, as far as the profile reads it. Structural, so the wire
 *  type satisfies it without the core importing the client. */
export type SavedAgentLike = {
  bot: {
    id: string;
    name: string;
    handle: string;
    avatar_url?: string | null;
    owner?:
      | { type: 'user'; user_id: string }
      | { type: 'team'; team_id: string }
      | null;
  };
  instructions: string;
  personal?: boolean;
  is_default?: boolean;
  paused?: { at: string } | null;
  mcp: BotApps;
  channel_scope: 'all' | 'selected';
  channel_ids: string[];
};

/** One of the viewer's personal bots, as its profile shows it. */
export type ProfileBot = {
  id: string;
  name: string;
  handle: string;
  avatarUrl?: string;
  instructions: string;
  isDefault: boolean;
  /** When it was paused, while it is. */
  pausedAt?: string;
  apps: BotApps;
  reach: BotReach;
};

/** The viewer's personal bot with this id; none for anybody else's, and for
 *  agents that are not personal bots. */
export function findProfileBot(
  agents: readonly SavedAgentLike[],
  viewerId: string | undefined,
  botId: string
): ProfileBot | undefined {
  const agent = agents.find(({ bot }) => bot.id === botId);
  const owner = agent?.bot.owner;
  if (!agent?.personal || !viewerId) return undefined;
  if (owner?.type !== 'user' || owner.user_id !== viewerId) return undefined;

  return {
    id: agent.bot.id,
    name: agent.bot.name,
    handle: agent.bot.handle,
    avatarUrl: agent.bot.avatar_url ?? undefined,
    instructions: agent.instructions,
    isDefault: agent.is_default === true,
    pausedAt: agent.paused?.at,
    apps: agent.mcp,
    reach: { scope: agent.channel_scope, channelIds: agent.channel_ids },
  };
}

/** A tag as the server takes it: Latin letters, digits, `-` and `_`. */
export function normalizeHandle(value: string): string {
  return value
    .toLowerCase()
    .replace(/^@/, '')
    .replace(/[^a-z0-9_-]+/g, '-')
    .replace(/^-+/, '');
}
