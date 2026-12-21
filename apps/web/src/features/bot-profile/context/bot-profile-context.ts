import {
  type Accessor,
  type Component,
  createContext,
  useContext,
} from 'solid-js';
import type {
  BotBrowser,
  HandBack,
  ScreenMode,
  SiteAccess,
} from '../browser/browser';
import type {
  ActionRequest,
  ExternalAction,
  WorkSession,
  WorkStep,
} from '../core/activity';
import type { BotMemory } from '../core/memory';
import type {
  ActionMode,
  ActionType,
  Grant,
  ModeSetting,
} from '../core/permissions';
import type {
  BotApp,
  BotApps,
  BotReach,
  ProfileBot,
} from '../core/profile-bot';
import type { BotProfileTab } from '../core/route';
import type { BotSkill } from '../core/skills';
import type {
  Automation,
  AutomationPriority,
  AutomationRuns,
  BotAutomations,
} from '../schedule/automations';
import type { BotCaps, SpendLimit, SpendReport } from '../spend/spend';

/** Something loaded. Once it is ready, a failed refresh keeps the last data. */
export type Read<T> = {
  status: Accessor<'loading' | 'failed' | 'ready'>;
  /** Undefined until it is ready. */
  data: Accessor<T | undefined>;
  retry(): void;
};

/** How a change went. `status` is the server's answer, 0 when none came. */
export type Outcome =
  | { ok: true }
  | {
      ok: false;
      status: number;
      message?: string;
      /** The tag belongs to a built-in agent. */
      handleReserved?: boolean;
    };

export type BotSource = {
  /** Ready without a bot when it is not one of the viewer's personal bots. */
  bot: Read<{ bot?: ProfileBot }>;
  saveIdentity(identity: {
    name: string;
    handle: string;
    avatarUrl?: string;
  }): Promise<Outcome>;
  saveInstructions(instructions: string): Promise<Outcome>;
  saveApps(apps: BotApps): Promise<Outcome>;
  saveReach(reach: BotReach): Promise<Outcome>;
  pause(): Promise<Outcome>;
  resume(): Promise<Outcome>;
  remove(): Promise<Outcome>;
  /** Stores a picture and answers its address. */
  uploadPicture(file: File): Promise<string>;
};

export type ActivitySource = {
  requests: Read<ActionRequest[]>;
  actions: Read<ExternalAction[]>;
  sessions: Read<WorkSession[]>;
  hasOlder: Accessor<boolean>;
  loadingOlder: Accessor<boolean>;
  loadOlder(): void;
  /** How many changes to the bot wait for the owner. */
  proposalCount: Accessor<number>;
  answer(requestId: string, answer: 'approve' | 'deny'): Promise<Outcome>;
};

export type MemorySource = {
  memory: Read<BotMemory>;
  editShared(line: number, revision: number, content: string): Promise<Outcome>;
  removeShared(line: number, revision: number): Promise<Outcome>;
  editOwn(id: string, content: string): Promise<Outcome>;
  removeOwn(id: string): Promise<Outcome>;
};

export type SkillsSource = {
  skills: Read<BotSkill[]>;
  setEnabled(skillId: string, enabled: boolean): Promise<Outcome>;
};

export type PermissionsSource = {
  modes: Read<ModeSetting[]>;
  setMode(actionType: ActionType, mode: ActionMode): Promise<Outcome>;
  grants: Read<Grant[]>;
  revoke(grantId: string): Promise<Outcome>;
};

/** An API key saved for the bot before Rox chose its model. */
export type ApiKeySource = {
  /** The provider it is for; ready without one when no key is saved. */
  key: Read<{ provider?: string }>;
  remove(): Promise<Outcome>;
};

/** Whether the bot looks for things to suggest on its own. */
export type InitiativeSource = {
  initiative: Read<{ enabled: boolean }>;
  setEnabled(enabled: boolean): Promise<Outcome>;
};

export type AutomationsSource = {
  automations: Read<BotAutomations>;
  /** Which automations stop first as the daily limit runs out. */
  setPriority(
    automationId: string,
    priority: AutomationPriority
  ): Promise<Outcome>;
};

/** What the automations' runs cost, and which events set them off. */
export type RunsSource = Read<AutomationRuns>;

export type SpendSource = {
  limit: Read<SpendLimit>;
  report: Read<SpendReport>;
  /** Saves both caps; one left out is taken away. */
  saveCaps(caps: BotCaps): Promise<Outcome>;
};

/** Where the schedule's and the spend's links lead. */
export type ProfileLinks = {
  openAutomation(automationId: string): void;
  openTab(tab: BotProfileTab): void;
};

/** A link to a live screen. Whoever has it sees the bot's browser: show it and
 *  forget it, and never put it in a cache, storage, a URL or a log. */
export type ScreenLink = { ok: true; url: string } | { ok: false };

/** The bot's own browser: what is on it, and who holds it. */
export type BrowserSource = {
  browser: Read<BotBrowser>;
  /** Whether this app can show a live screen; without it, no link is asked for
   *  and control can't be taken. */
  showsScreen: boolean;
  /** Asks for a new link each time. */
  openScreen(sessionId: string, mode: ScreenMode): Promise<ScreenLink>;
  /** Says the owner has the screen open; repeated while they do. */
  watching(sessionId: string): Promise<void>;
  /** Takes control. The bot does nothing until it is handed back. */
  take(sessionId: string): Promise<Outcome>;
  /** Handing it back `done` works only on a listed site, and saves the login. */
  handBack(sessionId: string, as: HandBack): Promise<Outcome>;
  /** Closes the browser. What was asked of the owner in it is over too. */
  close(sessionId: string): Promise<Outcome>;
};

/** The sites the bot's browser may visit, and its logins there. */
export type SitesSource = {
  sites: Read<SiteAccess[]>;
  add(site: string): Promise<Outcome>;
  remove(site: string): Promise<Outcome>;
  /** Forgets the login and leaves the site on the list. */
  signOut(site: string): Promise<Outcome>;
};

/** What deleting the bot takes with it. */
export type Belongings = {
  automations: number;
  logins: number;
  memories: number;
};

/**
 * Everything the profile reads and changes. Each function is a hook: call it
 * in a component's setup, so a tab loads only what it shows.
 */
export type BotProfileCapabilities = {
  bot(botId: Accessor<string>): BotSource;
  activity(botId: Accessor<string>): ActivitySource;
  steps(sessionId: Accessor<string>): Read<WorkStep[]>;
  memory(botId: Accessor<string>): MemorySource;
  skills(botId: Accessor<string>, search: Accessor<string>): SkillsSource;
  permissions(botId: Accessor<string>): PermissionsSource;
  initiative(botId: Accessor<string>): InitiativeSource;
  apiKey(botId: Accessor<string>): ApiKeySource;
  belongings(botId: Accessor<string>): Read<Belongings>;
  /** The names of the apps the viewer connected. */
  connectedApps(): Read<string[]>;
  /** The time zone the owner keeps time in. */
  timeZone(): Accessor<string>;
  automations(botId: Accessor<string>): AutomationsSource;
  runs(automations: Accessor<readonly Automation[]>): RunsSource;
  /** What the bot spent over the last `days`, today included. */
  spend(botId: Accessor<string>, days: Accessor<number>): SpendSource;
  links(botId: Accessor<string>): ProfileLinks;
  browser(botId: Accessor<string>): BrowserSource;
  sites(botId: Accessor<string>): SitesSource;
};

/** Where the profile's links lead. */
export type BotProfileHost = {
  openSession(sessionId: string): void;
  openChat(bot: ProfileBot): void;
  openConnections(): void;
  /** Leaves the profile of a bot that was deleted. */
  onDeleted(name: string): void;
};

/** Parts other features own. */
export type BotProfileSlots = {
  /** The changes to the bot that wait for its owner, with their answers. */
  Proposals: Component<{ botId: string }>;
  InstructionsEditor: Component<{
    markdown: string;
    onChange(markdown: string): void;
    disabled?: boolean;
    placeholder?: string;
  }>;
  AppPicker: Component<{
    selected: readonly BotApp[];
    onChange(apps: BotApp[]): void;
  }>;
  ChannelPicker: Component<{
    channelIds: string[];
    onChange(channelIds: string[]): void;
  }>;
};

export type BotProfileContextValue = {
  capabilities: BotProfileCapabilities;
  host: BotProfileHost;
  slots: BotProfileSlots;
};

const BotProfileContext = createContext<BotProfileContextValue>();

export const BotProfileProvider = BotProfileContext.Provider;

export function useBotProfile(): BotProfileContextValue {
  const value = useContext(BotProfileContext);
  if (!value) throw new Error('BotProfileProvider is missing');
  return value;
}
