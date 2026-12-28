import { match } from 'ts-pattern';

/** How a query the bot list depends on stands. */
export type ReadStatus = 'pending' | 'error' | 'success';

/** The fields of a saved agent a person's bot list reads. Structural, so the
 *  wire type satisfies it without the core importing the client. */
export type SavedAgentLike = {
  bot: {
    id: string;
    name: string;
    handle: string;
    avatar_url?: string | null;
    created_at: string;
    owner?:
      | { type: 'user'; user_id: string }
      | { type: 'team'; team_id: string }
      | null;
  };
  /** The owner's personal bot, on Rox's built-in runtime. */
  personal?: boolean;
  /** The bot its owner was given to start with. */
  is_default?: boolean;
  /** The pause, while there is one. */
  paused?: object | null;
};

/** How many personal bots one person can have; the server decides. */
export const MAX_PERSONAL_BOTS = 6;

/** One of the viewer's own bots or agents, as a circle or a row shows it. */
export type MyBot = {
  id: string;
  name: string;
  handle: string;
  avatarUrl?: string;
  isDefault: boolean;
  paused: boolean;
};

function toMyBot(agent: SavedAgentLike): MyBot {
  return {
    id: agent.bot.id,
    name: agent.bot.name,
    handle: agent.bot.handle,
    avatarUrl: agent.bot.avatar_url ?? undefined,
    isDefault: agent.is_default === true,
    paused: !!agent.paused,
  };
}

/** The agents `viewerId` owns alone, oldest first. */
function ownedAgents(
  agents: readonly SavedAgentLike[],
  viewerId: string | undefined
): SavedAgentLike[] {
  if (!viewerId) return [];
  return agents
    .filter(
      ({ bot }) => bot.owner?.type === 'user' && bot.owner.user_id === viewerId
    )
    .sort(
      (a, b) => Date.parse(a.bot.created_at) - Date.parse(b.bot.created_at)
    );
}

/** The viewer's personal bots: the default one, then the others, oldest first. */
export function myBots(
  agents: readonly SavedAgentLike[],
  viewerId: string | undefined
): MyBot[] {
  return ownedAgents(agents, viewerId)
    .filter((agent) => agent.personal)
    .map(toMyBot)
    .sort((a, b) => Number(b.isDefault) - Number(a.isDefault));
}

/** The viewer's private agents that run outside Rox, oldest first. */
export function myExternalAgents(
  agents: readonly SavedAgentLike[],
  viewerId: string | undefined
): MyBot[] {
  return ownedAgents(agents, viewerId)
    .filter((agent) => !agent.personal)
    .map(toMyBot);
}

/** Bots whose name or tag contains the search. */
export function matchBots(bots: readonly MyBot[], search: string): MyBot[] {
  const query = search.trim().toLocaleLowerCase();
  return bots.filter(
    (bot) =>
      bot.name.toLocaleLowerCase().includes(query) ||
      bot.handle.toLocaleLowerCase().includes(query)
  );
}

/** Where the viewer's bot list stands. `empty`: they deleted every bot. */
export type MyBotsState = 'loading' | 'creating' | 'failed' | 'empty' | 'list';

/**
 * Where the bot list stands, from the agents read and, for a viewer without a
 * bot, the request that gives them one. That request reloads the agents before
 * it answers `ready`, so `ready` with no bot means they deleted theirs.
 */
export function myBotsState(input: {
  agents: ReadStatus;
  botCount: number;
  defaultBot: { status: ReadStatus; state?: 'creating' | 'ready' };
}): MyBotsState {
  if (input.botCount > 0) return 'list';
  if (input.agents === 'pending') return 'loading';
  if (input.agents === 'error') return 'failed';
  return match(input.defaultBot)
    .returnType<MyBotsState>()
    .with({ status: 'error' }, () => 'failed')
    .with({ status: 'success', state: 'ready' }, () => 'empty')
    .otherwise(() => 'creating');
}
