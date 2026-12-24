/**
 * Pure host rules: manifest checks, the error budget, object type mapping,
 * identity keys and time caps. No Solid, no app imports.
 */
import { match, P } from 'ts-pattern';
import type {
  Contribution,
  EffectiveSet,
  EnabledPackage,
  ExtensionErrorCode,
  ExtensionModule,
  HostEventTopic,
  HostManifest,
  ObjectType,
  Platform,
  ProfileIdentity,
} from './types';
import { HOST_EVENT_TOPICS } from './types';

/** Cap for `activate` and for every handler promise. */
export const HOST_TIME_CAP_MS = 10_000;
/**
 * Cap for one on-demand `backgroundTask` run (host limit
 * `BACKGROUND_TASK_TIMEOUT_MS`); `limits.backgroundTaskTimeoutMs` may lower it.
 */
export const TASK_RUN_CAP_MS = 120_000;
/** This many errors inside the window suspend the package. */
export const ERROR_LIMIT = 5;
export const ERROR_WINDOW_MS = 60_000;

/** Kinds whose web side runs package code after activation. */
export const CODE_KINDS = new Set<Contribution['kind']>([
  'panel',
  'objectAction',
  'command',
  'settingsPage',
  'chatCard',
  'eventHandler',
  'styleSlot',
  'sidebarGroup',
  'slot',
  'documentProvider',
]);

/** Handler name the web module must export for this contribution, if any. */
export function webHandlerName(contribution: Contribution): string | undefined {
  return match(contribution)
    .with({ kind: 'panel' }, (c) => c.handler)
    .with({ kind: 'chatCard', render: 'component' }, (c) => c.handler)
    .with({ kind: 'chatCard' }, () => undefined)
    .with({ kind: 'eventHandler', runsOn: 'web' }, (c) => c.handler)
    .with({ kind: 'eventHandler' }, () => undefined)
    .with({ kind: 'backgroundTask', runsOn: 'web' }, (c) => c.handler)
    .with(
      {
        kind: P.union(
          'objectAction',
          'command',
          'settingsPage',
          'sidebarGroup',
          'composerSource'
        ),
      },
      (c) => c.handler
    )
    .with(
      { kind: P.union('styleSlot', 'slot', 'documentProvider') },
      (c) => c.handler
    )
    .with(
      {
        kind: P.union(
          'agentTool',
          'backgroundTask',
          'executorAdapter',
          'beforeToolCallAdvisor',
          'contentTransform',
          'agentSkill',
          'agentInstructions',
          'mcpServer',
          'theme'
        ),
      },
      () => undefined
    )
    .exhaustive();
}

/** True when a contribution runs on `platform` (empty/omitted inherits package `platforms`). */
export function isContributionOnPlatform(
  contribution: Contribution,
  platform: Platform
): boolean {
  return (
    !contribution.platforms ||
    contribution.platforms.length === 0 ||
    contribution.platforms.includes(platform)
  );
}

/**
 * True when a contribution is active under `enabled.enabledParts` on `platform`.
 * Contributions without `part` run whenever the package is enabled; when
 * `enabledParts` is `undefined`, every part declared by the manifest is enabled.
 */
export function isContributionEnabled(
  contribution: Contribution,
  enabled: Pick<EnabledPackage, 'enabledParts'>,
  platform: Platform
): boolean {
  if (!isContributionOnPlatform(contribution, platform)) return false;
  if (contribution.part === undefined) return true;
  if (enabled.enabledParts === undefined) return true;
  return enabled.enabledParts.includes(contribution.part);
}

export function sameEnabledParts(
  a: readonly string[] | undefined,
  b: readonly string[] | undefined
): boolean {
  if (a === undefined && b === undefined) return true;
  if (a === undefined || b === undefined) return false;
  const setA = new Set(a);
  const setB = new Set(b);
  if (setA.size !== setB.size) return false;
  for (const part of setA) {
    if (!setB.has(part)) return false;
  }
  return true;
}

/** Why a package cannot be enabled on this client, or undefined. */
export function enablementBlocker(
  manifest: HostManifest,
  platform: Platform
): ExtensionErrorCode | undefined {
  if (!manifest.platforms.includes(platform)) return 'PLATFORM_UNSUPPORTED';
  const unknownTopic = manifest.contributions.some(
    (c) =>
      isContributionOnPlatform(c, platform) &&
      c.kind === 'eventHandler' &&
      c.runsOn === 'web' &&
      c.events.some((e) => !isHostEventTopic(e))
  );
  if (unknownTopic) return 'CONTRACT_VIOLATION';
  return undefined;
}

/** Every declared web handler for active contributions exists in the loaded module. */
export function missingHandlers(
  manifest: HostManifest,
  module: ExtensionModule,
  filter?: (contribution: Contribution) => boolean
): readonly string[] {
  return manifest.contributions
    .filter((c) => (filter ? filter(c) : true))
    .map(webHandlerName)
    .filter((name): name is string => name !== undefined)
    .filter((name) => !(name in module.handlers));
}

/** Non-optional capabilities the effective set does not grant. */
export function missingGrants(
  manifest: HostManifest,
  enabled: EnabledPackage
): readonly string[] {
  const granted = new Set(enabled.grantedCapabilities);
  return manifest.permissions
    .filter((p) => !p.optional && !granted.has(p.capability))
    .map((p) => p.capability);
}

export function isHostEventTopic(topic: string): topic is HostEventTopic {
  return (HOST_EVENT_TOPICS as readonly string[]).includes(topic);
}

/** Stable key of the identity a registry belongs to. */
export function identityKey(identity: ProfileIdentity): string {
  return `${identity.userId}|${identity.teamId ?? '-'}|${identity.profileId}`;
}

export function sameIdentity(a: EffectiveSet, b: EffectiveSet): boolean {
  return identityKey(a.identity) === identityKey(b.identity);
}

/** Error timestamps inside the window, newest last; true when the limit is hit. */
export function recordError(
  history: readonly number[],
  now: number
): { history: number[]; limitReached: boolean } {
  const kept = history.filter((t) => now - t < ERROR_WINDOW_MS);
  kept.push(now);
  return { history: kept, limitReached: kept.length >= ERROR_LIMIT };
}

/** Entity type spelling from the soup to the contract object type. */
export function objectTypeFromEntity(entity: {
  type: string;
  subType?: { type: string } | null;
}): ObjectType | undefined {
  if (entity.type === 'document') {
    return entity.subType?.type === 'task' ? 'task' : 'document';
  }
  return match(entity.type)
    .returnType<ObjectType | undefined>()
    .with('project', () => 'project')
    .with('channel', () => 'channel')
    .with('channel_message', () => 'message')
    .with('email', () => 'email-thread')
    .with('agent_session', () => 'agent-session')
    .otherwise(() => undefined);
}

export function contributionsOf<K extends Contribution['kind']>(
  manifest: HostManifest,
  kind: K
): Extract<Contribution, { kind: K }>[] {
  return manifest.contributions.filter(
    (c): c is Extract<Contribution, { kind: K }> => c.kind === kind
  );
}

/** Agent tool name on the wire (`ext__<package>__<tool>`, `.` and `-` -> `_`). */
export function agentToolName(packageId: string, toolId: string): string {
  return `ext__${packageId.replace(/[.-]/g, '_')}__${toolId.replace(/-/g, '_')}`;
}
