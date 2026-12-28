import { match } from 'ts-pattern';
import type { ExternalAction } from '../../../generated/agent-harness/types.gen';
import type {
  AgentMcpServers,
  Agent as AgentRecord,
  CreateAgentRequest,
  PatchAgentRequest,
} from '../../../generated/storage/types.gen';
import { RoxNotFoundError, unwrap } from '../../utils';
import type { RoxClient } from '../../utils/client';
import { AgentSession } from '../agent-sessions/agent-session';
import { Channel } from '../channels/channel';
import type { Document } from '../documents/document';
import type { SystemSkill } from '../documents/system-skill';
import { RoxEntity } from '../entity';
import { Harness } from '../harnesses/harness';
import { type MemoryEntry, readMemoryEntries } from '../memory/entry';
import { Routine } from '../routines/routine';
import type { Team } from '../teams/team';
import {
  type ActionModeSetting,
  type BotActionGrant,
  type BotActionMode,
  type BotActionRequest,
  type BotActionType,
  type BotBrowser,
  BotBrowserLogin,
  BotBrowserSession,
  BotBrowserSite,
  type BotCaps,
  type BotExternalAction,
  type BotInitiative,
  type BotPause,
  BotProposal,
  BotSkill,
  type BotSpend,
  botPause,
  type PersonalBotSettings,
  writeBotSkill,
} from './personal-bot';

/**
 * The settings {@link Agent.update} changes; each one left out keeps its
 * current value.
 */
export type AgentPatch = {
  /** New instructions, whole. */
  instructions?: string;
  /**
   * New runtime: `in-memory`, `cursor`, or `macrod` with the registered
   * `host` that serves it. The current model may not exist on the new
   * runtime, so usually pass `defaultModel` with it.
   */
  runtime?: { harness: string; host?: Harness };
  /** New default model, as the runtime names it. */
  defaultModel?: string;
  /** Mentionable in every channel, or only in `channels`. */
  channels?: { scope: 'all' } | { scope: 'selected'; channels: Channel[] };
  /** The connected apps its sessions are handed. */
  apps?: AgentApps;
  /** Approve tool permission requests without asking, where the runtime allows it. */
  autoAcceptPermissions?: boolean;
  /** A coding agent (`true`) or a chat agent (`false`). */
  isCoding?: boolean;
};

/** Agent creation and replacement settings. */
export type AgentOptions = Omit<
  CreateAgentRequest,
  | 'channel_ids'
  | 'team_id'
  | 'harness_id'
  | 'auto_accept_permissions'
  | 'avatar_url'
  | 'channel_scope'
  | 'default_model'
  | 'is_coding'
> & {
  /** Channels the agent can access. */
  channels?: Channel[];
  /** Owning team. */
  team?: Team;
  /** Host running the agent. */
  host?: Harness;
  /** Whether tool permissions are automatically accepted. */
  autoAcceptPermissions?: boolean;
  /** Avatar URL. */
  avatarUrl?: string;
  /** Channel visibility policy. */
  channelScope: CreateAgentRequest['channel_scope'];
  /** Default model. */
  defaultModel: string;
  /** Whether this is a coding agent. */
  isCoding: boolean;
};

/** The connected apps an agent's sessions are handed. */
export type AgentApps =
  | {
      /** Whatever apps the person running the session has connected. */
      scope: 'owner_connections';
    }
  | {
      /** Exactly `servers`. */
      scope: 'selected';
      /** The apps, in the order the agent's author picked them. */
      servers: {
        /**
         * The integration's id, e.g. `linear` or `google` (one grant for
         * Drive, Docs and Sheets): a catalog app's `slug`, never one of its
         * products.
         */
        appSlug: string;
        /** Display name, e.g. `Linear`. */
        name: string;
      }[];
    };

/**
 * An agent persona backed by a bot identity. Its settings load from
 * {@link AgentNamespace.list}, so they exist only for configurable agents;
 * built-in personas such as Cursor have none, and are listed with
 * {@link AgentNamespace.coding}.
 *
 * One with {@link Agent.personal} is the user's own bot ("My bots"). Its owner
 * alone gives it more: a program's change to it is refused with a
 * `RoxForbiddenError` whose message says that it waits as a proposal in the
 * bot's chat. Tell the user it waits there; do not retry or work around it.
 */
export class Agent extends RoxEntity<AgentRecord> {
  /** Construct a lazy agent handle. */
  static byId(client: RoxClient, id: string): Agent {
    return new Agent(client, id);
  }

  /** Seed from a listed or created agent. */
  static from(client: RoxClient, record: AgentRecord): Agent {
    return new Agent(client, record.bot.id, record);
  }

  protected async fetch(): Promise<AgentRecord> {
    const record = unwrap(await this.client.storage.listAgents()).find(
      (a) => a.bot.id === this.id,
    );
    if (!record)
      throw new RoxNotFoundError(
        `Agent ${this.id} is not a configurable agent you can manage. Built-in personas such as Cursor have no settings; read the coding personas you can start with agents.coding().`,
      );
    return record;
  }

  /** Display name. */
  readonly name = this.mappedField('bot', (bot) => bot.name);

  /** Handle people `@` mention it by. */
  readonly handle = this.mappedField('bot', (bot) => bot.handle);

  /** What the agent is for, when its author said. */
  readonly description = this.mappedField(
    'bot',
    (bot) => bot.description ?? undefined,
  );

  /**
   * Runtime its sessions run on: `in-memory` (Macro), `cursor`,
   * `codex-cloud`, or `macrod` (a registered machine, named by
   * {@link Agent.host}).
   */
  readonly harness = this.field('harness');

  /**
   * Whether it is a coding agent, which works in a repository and answers a
   * mention with a live session, rather than a chat agent replying in the
   * thread.
   */
  readonly isCoding = this.field('is_coding');

  /**
   * Whether its sessions approve tool permission requests without asking,
   * where the runtime allows it.
   */
  readonly autoAcceptPermissions = this.mappedField(
    'auto_accept_permissions',
    (accept) => accept ?? false,
  );

  /** `all`: mentionable everywhere; `selected`: only in {@link Agent.channels}. */
  readonly channelScope = this.field('channel_scope');

  /** The connected apps its sessions are handed. */
  readonly apps = this.mappedField('mcp', agentApps);

  /** Agent instructions. */
  readonly instructions = this.field('instructions');

  /** Default model; absent for a personal bot, whose model Rox chooses. */
  readonly defaultModel = this.field('default_model');

  /**
   * Whether it is one of the user's own bots ("My bots"). The methods about
   * action modes, skills, memory, browser and caps are for these only.
   */
  readonly personal = this.mappedField('personal', (value) => value ?? false);

  /** Since when and by whom a personal bot is paused; `undefined` while it works. */
  readonly paused: () => Promise<BotPause | undefined> = this.mappedField(
    'paused',
    (pause) =>
      pause ? botPause(pause, (id) => Agent.byId(this.client, id)) : undefined,
  );

  /** Visible channels. */
  readonly channels = this.mappedField('channel_ids', (ids) =>
    ids.map((id) => Channel.byId(this.client, id)),
  );

  /** Host running this agent. */
  readonly host = this.mappedField('harness_id', (id) =>
    id ? Harness.byId(this.client, id) : undefined,
  );

  /**
   * Change only the settings in `patch`; every setting left out keeps its
   * current value. Instructions, channel and app lists are replaced whole:
   * to edit one, apply your change to the current value and pass the result.
   * Changes apply to sessions opened afterwards. Built-in personas cannot be
   * updated. A program changes nothing on a personal bot: this throws, and the
   * change waits for its owner as a proposal.
   *
   * @write
   * @idempotent
   */
  async update(patch: AgentPatch): Promise<void> {
    await this.mutate((c) =>
      c.storage.patchAgent({
        path: { agent_id: this.id },
        body: agentPatchBody(patch),
      }),
    );
  }

  /**
   * Replace every setting, including the name, handle and owning team:
   * fields left out of `options` return to their defaults. Use
   * {@link Agent.update} to change some settings and keep the rest.
   *
   * @destructive
   * @idempotent
   */
  async replace(options: AgentOptions): Promise<void> {
    await this.mutate((c) =>
      c.storage.updateAgent({
        path: { agent_id: this.id },
        body: agentBody(options),
      }),
    );
  }

  private listed: PersonalBotSettings | undefined;

  /**
   * What the owner chose for a personal bot: action modes, skills, and the
   * changes waiting for them. {@link AgentNamespace.list} has read it already,
   * and a listed bot serializes with it; this reads it again.
   *
   * @readonly
   */
  async settings(): Promise<PersonalBotSettings> {
    const [actionModes, skills, proposals] = await Promise.all([
      this.actionModes(),
      this.skills(),
      this.proposals(),
    ]);
    this.listed = { actionModes, skills, proposals };
    return this.listed;
  }

  /** Identity, loaded detail and, for a listed personal bot, its settings. */
  override toJSON() {
    return this.listed
      ? { ...super.toJSON(), settings: this.listed }
      : super.toJSON();
  }

  /**
   * Pause a personal bot: its work stops after the current step and its
   * routines wait. It still answers in its chats. An agent may pause itself;
   * only the owner resumes it, and missed runs are not made up.
   *
   * @write
   * @idempotent
   */
  async pause(): Promise<BotPause> {
    const pause = await this.mutate((c) =>
      c.storage.pauseBot({ path: { bot_id: this.id } }),
    );
    return botPause(pause, (id) => Agent.byId(this.client, id));
  }

  /**
   * Owner only: let a paused bot work again. An agent's program is refused with
   * 403 and nothing is proposed: ask the user to resume it in its profile.
   *
   * @write
   * @idempotent
   */
  async resume(): Promise<void> {
    await this.mutate((c) =>
      c.storage.resumeBot({ path: { bot_id: this.id } }),
    );
  }

  /**
   * The changes to a personal bot that wait for its owner, newest first. Only
   * the owner answers them, in the bot's chat.
   *
   * @readonly
   */
  async proposals(): Promise<BotProposal[]> {
    const agent = (id: string | null | undefined) =>
      id ? Agent.byId(this.client, id) : undefined;
    return unwrap(
      await this.client.storage.listBotProposals({
        query: { bot_id: this.id },
      }),
    ).map(
      (record) =>
        new BotProposal(
          agent(record.bot_id),
          agent(record.proposed_by),
          record,
        ),
    );
  }

  /**
   * What a personal bot does about every type of action: on its own, when
   * asked, after asking, or never. Paying, changing passwords and deleting for
   * good are left to the owner in every mode.
   *
   * @readonly
   */
  async actionModes(): Promise<ActionModeSetting[]> {
    return unwrap(
      await this.client.agentHarness.listBotActionModes({
        path: { bot_id: this.id },
      }),
    );
  }

  /**
   * Choose what a personal bot does about one type of action, from its next
   * action. A program may only choose a stricter mode than now; a freer one is
   * refused with 403, and only the owner chooses it, in the bot's profile.
   *
   * @write
   * @idempotent
   */
  async setActionMode(type: BotActionType, mode: BotActionMode): Promise<void> {
    unwrap(
      await this.client.agentHarness.setBotActionMode({
        path: { bot_id: this.id, action_type: type },
        body: { mode },
      }),
    );
  }

  /**
   * The standing permissions a personal bot and its automations have to act
   * without asking. Only the owner takes one back, in the bot's profile.
   *
   * @readonly
   */
  async actionGrants(): Promise<BotActionGrant[]> {
    return unwrap(
      await this.client.agentHarness.listBotActionGrants({
        path: { bot_id: this.id },
      }),
    ).map(({ actionType, automationId, recipients, grantedAt }) => ({
      actionType,
      recipients,
      grantedAt,
      automation: automationId
        ? Routine.byId(this.client, automationId)
        : undefined,
    }));
  }

  /**
   * What a personal bot waits for its owner to approve. Only they answer, in
   * the bot's chat or profile, within 24 hours.
   *
   * @readonly
   */
  async actionRequests(): Promise<BotActionRequest[]> {
    return unwrap(
      await this.client.agentHarness.listBotActionRequests({
        path: { bot_id: this.id },
      }),
    ).map(({ id: _id, botId: _botId, sessionId, ...request }) => ({
      ...request,
      session: AgentSession.byId(this.client, sessionId),
    }));
  }

  /**
   * What a personal bot did outside its owner's workspace, newest first, and
   * what allowed each.
   *
   * @readonly
   */
  async externalActions(): Promise<BotExternalAction[]> {
    return unwrap(
      await this.client.agentHarness.listBotExternalActions({
        path: { bot_id: this.id },
      }),
    ).map((action) => ({
      actionType: action.actionType,
      summary: action.summary,
      recipients: action.recipients,
      outcome: action.outcome,
      createdAt: action.createdAt,
      session: AgentSession.byId(this.client, action.sessionId),
      allowedBy: allowedBy(action),
    }));
  }

  /**
   * The skills turned on or off for a personal bot. A skill that is not listed
   * is on.
   *
   * @readonly
   */
  async skills(): Promise<BotSkill[]> {
    const { skills } = unwrap(
      await this.client.cognition.listBotSkills({ path: { bot_id: this.id } }),
    );
    return skills.map((record) => new BotSkill(this.client, this, record));
  }

  /**
   * Turn a skill on or off for a personal bot, from its next reply. A program
   * may only turn one off: turning it on throws and waits for the owner.
   *
   * @write
   * @mcp-exclude A built-in skill has no id-only reference an MCP call can pass.
   */
  async setSkill(
    skill: Document | SystemSkill,
    enabled: boolean,
  ): Promise<BotSkill> {
    return writeBotSkill(this.client, this, skill.id, enabled);
  }

  /**
   * What a personal bot noted for itself, oldest first. What every bot of the
   * user shares is {@link MemoryNamespace.read}.
   *
   * @readonly
   */
  async memory(): Promise<MemoryEntry[]> {
    return (await readMemoryEntries(this.client, this)) ?? [];
  }

  /**
   * Whether a personal bot can have a browser, and the one it has open: the page
   * it is on and whether the bot waits for its owner there.
   *
   * @readonly
   */
  async browser(): Promise<BotBrowser> {
    const { available, session } = unwrap(
      await this.client.storage.getBotBrowser({ path: { bot_id: this.id } }),
    );
    return {
      available,
      session: session
        ? new BotBrowserSession(this.client, this, session)
        : undefined,
    };
  }

  /**
   * The sites a personal bot's browser may visit. Only the owner adds one, in
   * the bot's profile.
   *
   * @readonly
   */
  async browserSites(): Promise<BotBrowserSite[]> {
    return unwrap(
      await this.client.storage.listBotBrowserSites({
        path: { bot_id: this.id },
      }),
    ).map(
      ({ site, addedAt }) =>
        new BotBrowserSite(this.client, this, site, addedAt),
    );
  }

  /**
   * The sites a personal bot is signed in to, and until when.
   *
   * @readonly
   */
  async browserLogins(): Promise<BotBrowserLogin[]> {
    return unwrap(
      await this.client.storage.listBotBrowserLogins({
        path: { bot_id: this.id },
      }),
    ).map(
      ({ site, savedAt, expiresAt }) =>
        new BotBrowserLogin(this.client, this, site, savedAt, expiresAt),
    );
  }

  /**
   * What a personal bot spent over the last `days` UTC days, today included (1
   * to 31, 1 by default): by day, background work apart from conversations,
   * and by automation. Today against the limit is {@link AgentNamespace.dailyLimit}.
   *
   * @readonly
   */
  async spend(options: { days?: number } = {}): Promise<BotSpend> {
    const { automations, ...report } = unwrap(
      await this.client.cognition.getBotSpend({
        path: { bot_id: this.id },
        query: { days: options.days },
      }),
    );
    return {
      ...report,
      automations: automations.map(({ automationId, ...automation }) => ({
        ...automation,
        automation: Routine.byId(this.client, automationId),
      })),
    };
  }

  /**
   * Whether a personal bot looks through its owner's services each working
   * morning and proposes things in its chat. It is off until the owner turns it on.
   *
   * @readonly
   */
  async initiative(): Promise<BotInitiative> {
    return unwrap(
      await this.client.scheduledAction.getBotInitiative({
        path: { bot_id: this.id },
      }),
    );
  }

  /**
   * Turn a personal bot's initiative on or off. An agent's program may only
   * turn it off: turning it on is refused with 403, so ask the user to do it.
   *
   * @write
   * @idempotent
   */
  async setInitiative(enabled: boolean): Promise<BotInitiative> {
    return unwrap(
      await this.client.scheduledAction.setBotInitiative({
        path: { bot_id: this.id },
        body: { enabled },
      }),
    );
  }

  /**
   * Owner only: change what a personal bot may spend on its own; a cap left out
   * stays. An agent's program is refused with 403: ask the user to set it in
   * the bot's profile. Read caps with {@link AgentNamespace.dailyLimit}.
   *
   * @write
   * @idempotent
   */
  async setCaps(caps: BotCaps): Promise<void> {
    unwrap(
      await this.client.scheduledAction.setBotCaps({
        path: { bot_id: this.id },
        body: {
          ...(caps.dailyMicros !== undefined && {
            dailyCapMicros: caps.dailyMicros,
          }),
          ...(caps.runMicros !== undefined && { runCapMicros: caps.runMicros }),
        },
      }),
    );
  }
}

function allowedBy(
  action: Pick<ExternalAction, 'grantId' | 'requestId'>,
): BotExternalAction['allowedBy'] {
  if (action.grantId) return 'grant';
  return action.requestId ? 'approval' : undefined;
}

function agentPatchBody(patch: AgentPatch): PatchAgentRequest {
  const body: PatchAgentRequest = {};
  if (patch.instructions !== undefined) body.instructions = patch.instructions;
  if (patch.runtime !== undefined) {
    body.harness = {
      harness: patch.runtime.harness,
      harness_id: patch.runtime.host?.id,
    };
  }
  if (patch.defaultModel !== undefined) body.default_model = patch.defaultModel;
  if (patch.channels !== undefined) {
    body.channels = match(patch.channels)
      .with({ scope: 'all' }, () => ({
        channel_scope: 'all' as const,
        channel_ids: [],
      }))
      .with({ scope: 'selected' }, ({ channels }) => ({
        channel_scope: 'selected' as const,
        channel_ids: channels.map((channel) => channel.id),
      }))
      .exhaustive();
  }
  if (patch.apps !== undefined) {
    body.mcp = match(patch.apps)
      .with({ scope: 'owner_connections' }, ({ scope }) => ({ scope }))
      .with({ scope: 'selected' }, ({ scope, servers }) => ({
        scope,
        servers: servers.map((server) => ({
          app_slug: server.appSlug,
          server_name: server.name,
        })),
      }))
      .exhaustive();
  }
  if (patch.autoAcceptPermissions !== undefined) {
    body.auto_accept_permissions = patch.autoAcceptPermissions;
  }
  if (patch.isCoding !== undefined) body.is_coding = patch.isCoding;
  return body;
}

function agentApps(mcp: AgentMcpServers): AgentApps {
  return match(mcp)
    .with({ scope: 'owner_connections' }, ({ scope }) => ({ scope }))
    .with({ scope: 'selected' }, ({ scope, servers }) => ({
      scope,
      servers: servers.map((server) => ({
        appSlug: server.app_slug,
        name: server.server_name,
      })),
    }))
    .exhaustive();
}

/** Convert entity references into the generated agent request. */
export function agentBody(options: AgentOptions): CreateAgentRequest {
  const {
    channels,
    team,
    host,
    autoAcceptPermissions,
    avatarUrl,
    channelScope,
    defaultModel,
    isCoding,
    ...rest
  } = options;
  return {
    ...rest,
    channel_ids: channels?.map((c) => c.id),
    team_id: team?.id,
    harness_id: host?.id,
    auto_accept_permissions: autoAcceptPermissions,
    avatar_url: avatarUrl,
    channel_scope: channelScope,
    default_model: defaultModel,
    is_coding: isCoding,
  };
}
