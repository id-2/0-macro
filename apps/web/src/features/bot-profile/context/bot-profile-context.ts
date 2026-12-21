import {
  type Accessor,
  type Component,
  createContext,
  useContext,
} from 'solid-js';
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
import type { BotSkill } from '../core/skills';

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
  | { ok: false; status: number; message?: string };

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
  belongings(botId: Accessor<string>): Read<Belongings>;
  /** The names of the apps the viewer connected. */
  connectedApps(): Read<string[]>;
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
