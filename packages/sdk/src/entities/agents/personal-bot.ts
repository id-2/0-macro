import type {
  ActionGrant,
  ActionModeSetting,
  ActionRequest,
  ExternalAction,
} from '../../../generated/agent-harness/types.gen';
import type {
  BotSkillEntry,
  BotSpendReport,
  SpendTotals,
} from '../../../generated/cognition/types.gen';
import type {
  BotLimit,
  Initiative,
} from '../../../generated/scheduled-action/types.gen';
import type {
  BotBrowserRequest as BotBrowserRequestRecord,
  BotBrowserSession as BotBrowserSessionRecord,
  BotPause as BotPauseRecord,
  BotProposal as BotProposalRecord,
} from '../../../generated/storage/types.gen';
import { unwrap } from '../../utils';
import type { RoxClient } from '../../utils/client';
import type { AgentSession } from '../agent-sessions/agent-session';
import type { Routine } from '../routines/routine';
import type { Agent } from './agent';

export type { ActionModeSetting, Initiative as BotInitiative };

/** A type of action whose mode a bot's owner chooses. */
export type BotActionType = ActionModeSetting['actionType'];

/**
 * How far a bot goes on its own, from most to least: `do_it`, `do_if_asked`
 * (only in a turn its owner started), `ask_first`, `hand_over`.
 */
export type BotActionMode = ActionModeSetting['mode'];

/** A personal bot's pause. It still answers in its chats. */
export type BotPause = {
  /** When it was paused. */
  at: string;
  /** Its owner in person, or a program with their access. */
  by: 'owner' | 'program';
  /** The agent whose program paused it, when known; it can be the bot itself. */
  agent: Agent | undefined;
};

/** What the owner chose for a personal bot, as its profile shows it. */
export type PersonalBotSettings = {
  /** What it does about each type of action. */
  actionModes: ActionModeSetting[];
  /** Skills turned on or off for it. A skill that is not here is on. */
  skills: BotSkill[];
  /** Changes waiting for its owner. */
  proposals: BotProposal[];
};

/** A standing permission a bot's owner gave. */
export type BotActionGrant = Pick<
  ActionGrant,
  'actionType' | 'recipients' | 'grantedAt'
> & {
  /** The one automation it is for; absent when it is the bot's own. */
  automation: Routine | undefined;
};

/** Something a bot asked its owner to approve. */
export type BotActionRequest = Omit<
  ActionRequest,
  'id' | 'botId' | 'sessionId'
> & {
  /** The conversation it asked in. */
  session: AgentSession;
};

/** Something a bot did outside its owner's workspace. */
export type BotExternalAction = Pick<
  ExternalAction,
  'actionType' | 'summary' | 'recipients' | 'outcome' | 'createdAt'
> & {
  /** The conversation or run it acted in. */
  session: AgentSession;
  /** What allowed it: a standing permission or an approval of its owner. */
  allowedBy: 'grant' | 'approval' | undefined;
};

/** Whether a personal bot can have a browser, and the one it has open. */
export type BotBrowser = {
  /** `false` where bots can't open browsers at all. */
  available: boolean;
  /** One that waits for its owner, or else the newest. */
  session: BotBrowserSession | undefined;
};

/** What a bot asked its owner to do in its browser, and where that stands. */
export type BotBrowserRequest = Omit<BotBrowserRequestRecord, 'id'>;

/** The daily limit all of the user's bots share. Amounts are micro-dollars. */
export type BotDailyLimit = Omit<BotLimit, 'bots'> & {
  /** Each bot's part: what it spent today, and its own caps when it has any. */
  bots: {
    bot: Agent;
    spentMicros: number;
    dailyCapMicros: number | undefined;
    runCapMicros: number | undefined;
  }[];
};

/** What a personal bot spent, by day and by automation. Amounts are micro-dollars. */
export type BotSpend = Omit<BotSpendReport, 'automations'> & {
  /** Automations that spent anything, dearest first. One may be deleted by now. */
  automations: { automation: Routine; runs: number; spend: SpendTotals }[];
};

/** What a bot may spend on its own, in micro-dollars; `null` removes a cap. */
export type BotCaps = {
  /** In one UTC day. */
  dailyMicros?: number | null;
  /** In one run. */
  runMicros?: number | null;
};

export function botPause(
  pause: BotPauseRecord,
  agent: (id: string) => Agent,
): BotPause {
  return {
    at: pause.at,
    by: pause.by.type,
    agent:
      pause.by.type === 'program' && pause.by.bot_id
        ? agent(pause.by.bot_id)
        : undefined,
  };
}

/**
 * A skill turned on or off for a personal bot.
 *
 * @mcp-exclude Built from a listing record; no id-only reference an MCP call can pass.
 */
export class BotSkill {
  constructor(
    private readonly client: RoxClient,
    /** The bot. */
    readonly bot: Agent,
    private readonly record: BotSkillEntry,
  ) {}

  /** The skill's id, as {@link DocumentNamespace.skills} lists it. */
  get id(): string {
    return this.record.skillId;
  }

  /** Whether the bot may use the skill. */
  get enabled(): boolean {
    return this.record.enabled;
  }

  /** When this last changed. */
  get updatedAt(): string {
    return this.record.updatedAt;
  }

  /**
   * Turn the skill on or off, from the bot's next reply. An agent's program may
   * only turn it off: turning it on is refused and waits for the owner.
   *
   * @write
   * @idempotent
   */
  async setEnabled(enabled: boolean): Promise<BotSkill> {
    return writeBotSkill(this.client, this.bot, this.id, enabled);
  }

  /** Serialize without the authenticated client. */
  toJSON() {
    return this.record;
  }
}

export async function writeBotSkill(
  client: RoxClient,
  bot: Agent,
  skillId: string,
  enabled: boolean,
): Promise<BotSkill> {
  const record = unwrap(
    await client.cognition.setBotSkill({
      path: { bot_id: bot.id, skill_id: skillId },
      body: { enabled },
    }),
  );
  return new BotSkill(client, bot, record);
}

/**
 * A change to a personal bot that a program asked for. Nothing changed yet:
 * its owner applies or rejects it in the bot's chat, and no program can.
 *
 * @mcp-exclude Built from a listing record; no id-only reference an MCP call can pass.
 */
export class BotProposal {
  constructor(
    /** The bot to change; absent for a new bot. */
    readonly bot: Agent | undefined,
    /** The agent whose program asked, when known. */
    readonly proposedBy: Agent | undefined,
    /** The change, the values it replaces, its status and its expiry. */
    readonly record: BotProposalRecord,
  ) {}

  /** The proposal's id. */
  get id(): string {
    return this.record.id;
  }

  /** Serialize without the authenticated client. */
  toJSON() {
    return this.record;
  }
}

/**
 * A browser a personal bot has open. Only its owner, in the app, sees its screen
 * or takes it over.
 *
 * @mcp-exclude Built from a listing record; no id-only reference an MCP call can pass.
 */
export class BotBrowserSession {
  constructor(
    private readonly client: RoxClient,
    /** The bot. */
    readonly bot: Agent,
    private readonly record: BotBrowserSessionRecord,
  ) {}

  /** The browser's id. */
  get id(): string {
    return this.record.id;
  }

  /** The host of the page it is on; absent on a blank one. */
  get host(): string | undefined {
    return this.record.host ?? undefined;
  }

  /** The page's address, without what follows its path. */
  get url(): string | undefined {
    return this.record.url ?? undefined;
  }

  /**
   * A mark that changes when another tab comes on screen, such as the window of
   * a sign-in; absent while it isn't known. It names and opens nothing.
   */
  get tab(): string | undefined {
    return this.record.tab ?? undefined;
  }

  /** When it was opened. */
  get openedAt(): string {
    return this.record.openedAt;
  }

  /**
   * Whose turn it is: `working` (the bot's), `waiting` (the bot asked its owner
   * to take over) or `taken` (its owner's).
   */
  get state(): BotBrowserSessionRecord['state'] {
    return this.record.state;
  }

  /** What the bot asked its owner last; absent when it asked nothing. */
  get request(): BotBrowserRequest | undefined {
    if (!this.record.request) return undefined;
    const { id: _, ...request } = this.record.request;
    return request;
  }

  /**
   * Close the browser. What its owner was asked to do in it is over too.
   *
   * @destructive
   * @idempotent
   */
  async close(): Promise<void> {
    unwrap(
      await this.client.storage.closeBotBrowser({
        path: { bot_id: this.bot.id, browser_session_id: this.id },
      }),
    );
  }

  /** Serialize without the authenticated client. */
  toJSON() {
    return this.record;
  }
}

/**
 * A site a personal bot's browser may visit, with everything under it.
 *
 * @mcp-exclude Built from a listing record; no id-only reference an MCP call can pass.
 */
export class BotBrowserSite {
  constructor(
    private readonly client: RoxClient,
    /** The bot. */
    readonly bot: Agent,
    /** The site's domain name, such as `example.com`. */
    readonly site: string,
    /** When its owner added it. */
    readonly addedAt: string,
  ) {}

  /**
   * Take the site off the list and forget the bot's login there. Browsers the
   * bot has open are closed. Only the owner can add it back.
   *
   * @destructive
   * @idempotent
   */
  async remove(): Promise<void> {
    unwrap(
      await this.client.storage.removeBotBrowserSite({
        path: { bot_id: this.bot.id, site: this.site },
      }),
    );
  }

  /** Serialize without the authenticated client. */
  toJSON() {
    return { site: this.site, addedAt: this.addedAt };
  }
}

/**
 * A site a personal bot is signed in to. The login itself is never returned.
 *
 * @mcp-exclude Built from a listing record; no id-only reference an MCP call can pass.
 */
export class BotBrowserLogin {
  constructor(
    private readonly client: RoxClient,
    /** The bot. */
    readonly bot: Agent,
    /** The site's domain name. */
    readonly site: string,
    /** When its owner last signed in. */
    readonly savedAt: string,
    /** When the bot stops using it. */
    readonly expiresAt: string,
  ) {}

  /**
   * Forget the login. Browsers the bot has open are closed, and its owner has to
   * sign in there again.
   *
   * @destructive
   * @idempotent
   */
  async revoke(): Promise<void> {
    unwrap(
      await this.client.storage.revokeBotBrowserLogin({
        path: { bot_id: this.bot.id, site: this.site },
      }),
    );
  }

  /** Serialize without the authenticated client. */
  toJSON() {
    return {
      site: this.site,
      savedAt: this.savedAt,
      expiresAt: this.expiresAt,
    };
  }
}
