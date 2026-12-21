import { match } from 'ts-pattern';

export type BotChannels = {
  channel_scope: 'all' | 'selected';
  channel_ids: string[];
};

export type BotApps =
  | { scope: 'owner_connections' }
  | { scope: 'selected'; servers: { server_name: string }[] };

/** The parts of a personal bot an edit names; the rest stay as they are. */
export type BotEdit = {
  name?: string | null;
  handle?: string | null;
  description?: string | null;
  avatar_url?: string | null;
  instructions?: string | null;
  channels?: BotChannels | null;
  mcp?: BotApps | null;
  auto_accept_permissions?: boolean | null;
  is_coding?: boolean | null;
};

export type ProposedBotChange =
  | ({ kind: 'edit_bot' } & BotEdit)
  | ({ kind: 'create_bot' } & BotEdit)
  | { kind: 'join_channel'; channel_id: string }
  | { kind: 'enable_skill'; skill_id: string }
  | { kind: 'enable_routine'; routine_id: string }
  | {
      kind: 'set_routine_priority';
      routine_id: string;
      priority: 'normal' | 'important';
    };

/** A change to a personal bot that a program asked for and its owner answers. */
export type BotProposal = {
  id: string;
  bot_id?: string | null;
  change: ProposedBotChange;
  /** What an edit replaces, as it was when it was proposed. */
  previous?: BotEdit | null;
  /** The name of the skill, routine or channel the change is about. */
  subject?: string | null;
};

export type ProposalField =
  | 'name'
  | 'handle'
  | 'description'
  | 'picture'
  | 'instructions'
  | 'channels'
  | 'apps'
  | 'permissions'
  | 'coding';

export type ProposalValue =
  | { type: 'text'; text: string }
  | { type: 'picture'; url: string }
  | { type: 'channels'; count: number | 'all' }
  | { type: 'apps'; names: string[] | 'owner' }
  | { type: 'flag'; on: boolean };

export type ProposalRow = {
  field: ProposalField;
  /** Absent for a new bot, which replaces nothing. */
  before?: ProposalValue;
  after: ProposalValue;
};

function editValues(edit: BotEdit): Map<ProposalField, ProposalValue> {
  const values = new Map<ProposalField, ProposalValue>();
  const text = (field: ProposalField, value: string | null | undefined) => {
    if (value != null) values.set(field, { type: 'text', text: value });
  };

  text('name', edit.name);
  text('handle', edit.handle && `@${edit.handle}`);
  text('description', edit.description);
  if (edit.avatar_url != null)
    values.set('picture', { type: 'picture', url: edit.avatar_url });
  text('instructions', edit.instructions);
  if (edit.channels)
    values.set('channels', {
      type: 'channels',
      count:
        edit.channels.channel_scope === 'all'
          ? 'all'
          : edit.channels.channel_ids.length,
    });
  if (edit.mcp)
    values.set('apps', {
      type: 'apps',
      names: match(edit.mcp)
        .with({ scope: 'owner_connections' }, () => 'owner' as const)
        .with({ scope: 'selected' }, ({ servers }) =>
          servers.map((server) => server.server_name)
        )
        .exhaustive(),
    });
  if (edit.auto_accept_permissions != null)
    values.set('permissions', {
      type: 'flag',
      on: edit.auto_accept_permissions,
    });
  if (edit.is_coding != null)
    values.set('coding', { type: 'flag', on: edit.is_coding });

  return values;
}

/** Each part an edit or a new bot sets, beside what it replaces. */
export function proposalRows(proposal: BotProposal): ProposalRow[] {
  const { change } = proposal;
  if (change.kind !== 'edit_bot' && change.kind !== 'create_bot') return [];

  const before = editValues(proposal.previous ?? {});
  return [...editValues(change)].map(([field, after]) => ({
    field,
    before: before.get(field),
    after,
  }));
}

/** What a bot has now of the parts an outdated proposal would have changed. */
export function currentRows(current: BotEdit): ProposalRow[] {
  return [...editValues(current)].map(([field, after]) => ({ field, after }));
}
