import type { Result } from 'neverthrow';
import {
  type Accessor,
  createContext,
  type ParentProps,
  useContext,
} from 'solid-js';
import type { BotPart, BotTemplate, OwnBot, TemplateBot } from '../core/bots';
import type {
  ActiveTheme,
  ApplyOutcome,
  Change,
  ContributionToggle,
  ExtensionDetails,
  ExtensionFailure,
  ExtensionPack,
  ExtensionPlatform,
  ExtensionSummary,
  Plan,
  ProfileList,
  SlotHolderEntry,
} from '../core/types';

export type ExtensionResult<T> = Promise<Result<T, ExtensionFailure>>;

/**
 * A read the surface watches. `data` is undefined until the first answer for
 * the current input; it stays while a later refetch fails, and `failure`
 * then reports the failure beside it.
 */
export type Loadable<T> = {
  data: Accessor<T | undefined>;
  loading: Accessor<boolean>;
  failure: Accessor<ExtensionFailure | undefined>;
  retry(): void;
};

export type CatalogInput = {
  profileId: string;
  query: string;
  scope: 'all' | 'installed' | 'updates';
  category?: string;
  compat?: 'compatible' | 'all';
  platform?: ExtensionPlatform;
  access?: string;
};

/**
 * The one management service, as the surface needs it. Search matching,
 * plans, consent and permission checks happen in the service, so the agent
 * tool, the SDK and this UI get the same answers.
 */
export type ExtensionsSource = {
  profiles(): Loadable<ProfileList>;
  catalog(
    input: Accessor<CatalogInput | undefined>
  ): Loadable<ExtensionSummary[]>;
  details(
    input: Accessor<{ profileId: string; packageId: string } | undefined>
  ): Loadable<ExtensionDetails>;
  /** Writes a `planned` operation row; nothing changes yet. */
  plan(profileId: string, changes: Change[]): ExtensionResult<Plan>;
  /** A person's stored consent to exactly this plan digest. */
  consent(plan: Plan): ExtensionResult<void>;
  apply(plan: Plan): ExtensionResult<ApplyOutcome>;
  /** The stored result or current phase of an operation whose answer was lost. */
  operation(plan: Plan): ExtensionResult<ApplyOutcome>;
  revoke(
    profileId: string,
    packageId: string,
    capabilities: string[],
    operationId: string
  ): ExtensionResult<void>;
  checkHealth(profileId: string, packageId: string): ExtensionResult<void>;
  slotHolders?(profileId: string): ExtensionResult<SlotHolderEntry[]>;
  setSlotHolder?(
    profileId: string,
    slotId: string,
    qualifier: string,
    choice: string
  ): ExtensionResult<SlotHolderEntry>;
  packs?(): ExtensionResult<ExtensionPack[]>;
  activeTheme?(profileId: string): ExtensionResult<ActiveTheme | null>;
  setActiveTheme?(
    profileId: string,
    input: {
      packageId: string | null;
      themeId: string | null;
      tokens: Record<string, string>;
    }
  ): ExtensionResult<ActiveTheme | null>;
  contributionToggles?(
    profileId: string,
    packageId: string
  ): ExtensionResult<ContributionToggle[]>;
  setContributionToggle?(
    profileId: string,
    packageId: string,
    contributionId: string,
    disabled: boolean
  ): ExtensionResult<ContributionToggle>;
};

/** Bots made from catalog templates, and what installing one needs. */
export type BotsSource = {
  /** A new sign-in cancels any pending navigation, even for the same owner. */
  session: Accessor<number | undefined>;
  /** Every template the catalog offers. */
  templates(): Loadable<BotTemplate[]>;
  /** The person's bots made from templates, with what a newer release offers. */
  installed(): Loadable<TemplateBot[]>;
  /** All personal bots of the person: each takes one of their slots. */
  own(): Loadable<OwnBot[]>;
  /** One bot as the service has it now, past any cached list. */
  read(botId: string): Promise<OwnBot | undefined>;
  /** Takes `parts` of the offered release; the rest is not offered again. */
  update(
    botId: string,
    version: string,
    parts: BotPart[]
  ): ExtensionResult<void>;
  /** Starts connecting an app. Call it inside the click: it may open a tab. */
  connect(app: string): Promise<'connected' | 'closed' | 'failed'>;
  /** Whether an automation can start on the day a task is due. */
  taskDates: Accessor<boolean>;
  /** Zone the schedules of a new bot run in. */
  timeZone: Accessor<string>;
};

export type ExtensionsCapabilities = {
  source: ExtensionsSource;
  bots: BotsSource;
  /** Interface language; package texts pick it, then English. */
  language: Accessor<string>;
  /** Platform of this device, for the "unsupported" state. */
  device: ExtensionPlatform;
  /** A fresh idempotency key for revoke. */
  newOperationId(): string;
};

const ExtensionsContext = createContext<ExtensionsCapabilities>();

export function ExtensionsProvider(
  props: ParentProps<{ value: ExtensionsCapabilities }>
) {
  return (
    <ExtensionsContext.Provider value={props.value}>
      {props.children}
    </ExtensionsContext.Provider>
  );
}

export function useExtensions(): ExtensionsCapabilities {
  const value = useContext(ExtensionsContext);
  if (!value) throw new Error('ExtensionsProvider is required');
  return value;
}
