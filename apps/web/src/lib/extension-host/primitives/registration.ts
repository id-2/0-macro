/**
 * Registration of manifest rows for every contribution kind, and the records
 * the host keeps per enabled package. Rows come from manifest data; no
 * package code runs here except a `styleSlot` handler of an active package.
 */
import { fireAndForget } from '@core/util/fireAndForget';
import type {
  ObjectRef,
  SidebarGroupProjection,
  SidebarTarget,
} from '@rox-one/extension-sdk';
import {
  createEffect,
  type Owner,
  onCleanup,
  runWithOwner,
  untrack,
} from 'solid-js';
import { match } from 'ts-pattern';
import type { CommandSink, ExtensionHostServices } from '../context/contracts';
import type { DisposalScope } from '../core/disposal-scope';
import {
  HOST_TIME_CAP_MS,
  isContributionEnabled,
  isHostEventTopic,
} from '../core/rules';
import type {
  ContributionKind,
  ContributionOf,
  EnabledPackage,
  ExtensionEntry,
  ExtensionModule,
  Host,
  HostEventTopic,
  HostManifest,
  PackageId,
} from '../core/types';
import type { HostEventBus } from './event-bus';
import type { HostHealth } from './health';
import type { ExtensionRegistries, RegistryRow } from './registries';
import { settle } from './settle';
import type { SidebarGroupRegistry } from './sidebar-groups';
import type {
  AppliedStyleSlot,
  StyleSlotManager,
  ThemeRegistration,
} from './style-slots';

/** What package code receives: the SDK's `Host`, built per activation. */
export type PackageHost = Host;

export type ActiveState = {
  module: ExtensionModule;
  scope: DisposalScope;
  disposeRoot: () => void;
  host: PackageHost;
  /** Owner of the activation root; effects of the activation live under it. */
  owner: Owner | null;
};

export type PackageRecord = {
  manifest: HostManifest;
  enabled: EnabledPackage;
  entry: ExtensionEntry;
  profileId: string;
  generation: number;
  /** Manifest rows: palette rows, menu rows, bus listeners, data records. */
  scope: DisposalScope;
  disposeRoot: () => void;
  active?: ActiveState;
  activation?: Promise<boolean>;
  errors: number[];
};

export function rowKey(packageId: PackageId, contributionId: string): string {
  return `${packageId}/${contributionId}`;
}

export function splitKey(key: string): {
  packageId: PackageId;
  contributionId: string;
} {
  const slash = key.lastIndexOf('/');
  return {
    packageId: key.slice(0, slash),
    contributionId: key.slice(slash + 1),
  };
}

export type RegistrationDeps = {
  services: ExtensionHostServices;
  registries: ExtensionRegistries;
  health: HostHealth;
  bus: HostEventBus;
  styleSlots: StyleSlotManager | undefined;
  sidebarGroups: SidebarGroupRegistry;
  /** Optional stub hook for W0-E theme service registration. */
  onThemeRegistered?: (theme: ThemeRegistration) => () => void;
  /** Whether `styleSlot`, `sidebarGroup`, and `theme` rows may change the screen. */
  surfacesEnabled: () => boolean;
  runCommand: (key: string) => Promise<void>;
  deliver: (
    id: PackageId,
    generation: number,
    contribution: ContributionOf<'eventHandler'>,
    topic: HostEventTopic,
    event: unknown
  ) => Promise<void>;
  resolveSidebarGroup: (
    key: string,
    target: SidebarTarget,
    items: readonly ObjectRef[]
  ) => Promise<SidebarGroupProjection>;
};

export type Registration = {
  /** Registers every declared contribution. Call under the record's root. */
  registerManifestRows(record: PackageRecord): void;
  /** Applies the tokens `styleSlot` handlers return, once a package is active. */
  bindHandlerStyleSlots(
    record: PackageRecord,
    active: ActiveState
  ): Promise<void>;
};

export function createRegistration(deps: RegistrationDeps): Registration {
  const { services, registries, health, bus, styleSlots } = deps;

  const register = <K extends ContributionKind>(
    record: PackageRecord,
    kind: K,
    contribution: ContributionOf<K>
  ) => {
    const row: RegistryRow<K> = {
      key: rowKey(record.manifest.id, contribution.id),
      packageId: record.manifest.id,
      namespace: record.manifest.locales.namespace,
      contribution,
    };
    const unregister = registries.register(kind, row);
    record.scope.add(`${kind}:${contribution.id}`, () => {
      unregister();
      health.refreshCounts(record.manifest.id);
    });
  };

  const registerCommand = (
    record: PackageRecord,
    sink: CommandSink,
    contribution: ContributionOf<'command'>
  ) => {
    register(record, 'command', contribution);
    const key = rowKey(record.manifest.id, contribution.id);
    const namespace = record.manifest.locales.namespace;
    const unregister = sink.register({
      key,
      title: () => services.translate(namespace, contribution.titleKey),
      keywords: (contribution.keywordKeys ?? []).map((k) =>
        services.translate(namespace, k)
      ),
      run: () => fireAndForget(deps.runCommand(key), 'extension-host'),
    });
    record.scope.add(`hotkey:${contribution.id}`, unregister);
  };

  const registerEventHandler = (
    record: PackageRecord,
    contribution: ContributionOf<'eventHandler'>
  ) => {
    register(record, 'eventHandler', contribution);
    if (contribution.runsOn !== 'web') return;
    for (const topic of contribution.events) {
      if (!isHostEventTopic(topic)) continue;
      const off = bus.on(topic, (event) =>
        fireAndForget(
          deps.deliver(
            record.manifest.id,
            record.generation,
            contribution,
            topic,
            event
          ),
          'extension-host'
        )
      );
      record.scope.add(`bus:${contribution.id}:${topic}`, off);
    }
  };

  /**
   * Writes the tokens while the surfaces flag is on and reverts them when it
   * turns off or the scope is disposed. Call under the owner of `scope`.
   */
  const bindStyleTokens = (
    record: PackageRecord,
    contribution: ContributionOf<'styleSlot'>,
    tokens: Readonly<Record<string, string | undefined>>,
    scope: DisposalScope
  ) => {
    if (!styleSlots) return;
    let applied: AppliedStyleSlot | undefined;
    const release = () => {
      applied?.dispose();
      applied = undefined;
    };
    createEffect(() => {
      if (!deps.surfacesEnabled()) return;
      untrack(() => {
        try {
          applied = styleSlots.apply({
            key: rowKey(record.manifest.id, contribution.id),
            slot: contribution.slot,
            allowedTokens: contribution.allowedTokens,
            tokens,
          });
        } catch (error) {
          health.fail(record, 'CONTRACT_VIOLATION', error, contribution.id);
        }
      });
      onCleanup(release);
    });
    scope.add(`style:${contribution.id}`, release);
  };

  const registerStyleSlot = (
    record: PackageRecord,
    contribution: ContributionOf<'styleSlot'>
  ) => {
    register(record, 'styleSlot', contribution);
    // Handler tokens wait for activation; see `bindHandlerStyleSlots`.
    if (contribution.tokens) {
      bindStyleTokens(record, contribution, contribution.tokens, record.scope);
    }
  };

  const registerSidebarGroup = (
    record: PackageRecord,
    contribution: ContributionOf<'sidebarGroup'>
  ) => {
    register(record, 'sidebarGroup', contribution);
    const key = rowKey(record.manifest.id, contribution.id);
    const unregister = deps.sidebarGroups.register({
      key,
      packageId: record.manifest.id,
      target: contribution.target,
      supportsBulkActions: contribution.supportsBulkActions ?? false,
      resolve: (items) =>
        deps.resolveSidebarGroup(key, contribution.target, items),
    });
    record.scope.add(`sidebar-group:${contribution.id}`, unregister);
  };

  const registerThemeContribution = (
    record: PackageRecord,
    contribution: ContributionOf<'theme'>
  ) => {
    register(record, 'theme', contribution);
    if (!deps.onThemeRegistered) return;
    const key = rowKey(record.manifest.id, contribution.id);
    const theme: ThemeRegistration = {
      key,
      packageId: record.manifest.id,
      id: contribution.id,
      labelKey: contribution.labelKey,
      appearance: contribution.appearance,
      tokens: contribution.tokens,
    };
    let unregister: (() => void) | undefined;
    const release = () => {
      unregister?.();
      unregister = undefined;
    };
    createEffect(() => {
      if (!deps.surfacesEnabled()) return;
      untrack(() => {
        try {
          unregister = deps.onThemeRegistered?.(theme);
        } catch (error) {
          health.fail(record, 'CONTRACT_VIOLATION', error, contribution.id);
        }
      });
      onCleanup(release);
    });
    record.scope.add(`theme:${contribution.id}`, release);
  };

  const registerManifestRows = (record: PackageRecord) => {
    for (const contribution of record.manifest.contributions) {
      if (
        !isContributionEnabled(contribution, record.enabled, services.platform)
      ) {
        continue;
      }
      match(contribution)
        .with({ kind: 'command' }, (c) =>
          registerCommand(record, services.commands, c)
        )
        .with({ kind: 'eventHandler' }, (c) => registerEventHandler(record, c))
        .with({ kind: 'panel' }, (c) => register(record, 'panel', c))
        .with({ kind: 'objectAction' }, (c) =>
          register(record, 'objectAction', c)
        )
        .with({ kind: 'settingsPage' }, (c) =>
          register(record, 'settingsPage', c)
        )
        .with({ kind: 'chatCard' }, (c) => register(record, 'chatCard', c))
        .with({ kind: 'agentTool' }, (c) => register(record, 'agentTool', c))
        .with({ kind: 'backgroundTask' }, (c) =>
          register(record, 'backgroundTask', c)
        )
        .with({ kind: 'executorAdapter' }, (c) =>
          register(record, 'executorAdapter', c)
        )
        .with({ kind: 'beforeToolCallAdvisor' }, (c) =>
          register(record, 'beforeToolCallAdvisor', c)
        )
        .with({ kind: 'styleSlot' }, (c) => registerStyleSlot(record, c))
        .with({ kind: 'sidebarGroup' }, (c) => registerSidebarGroup(record, c))
        .with({ kind: 'slot' }, (c) => register(record, 'slot', c))
        .with({ kind: 'contentTransform' }, (c) =>
          register(record, 'contentTransform', c)
        )
        .with({ kind: 'composerSource' }, (c) =>
          register(record, 'composerSource', c)
        )
        .with({ kind: 'documentProvider' }, (c) =>
          register(record, 'documentProvider', c)
        )
        .with({ kind: 'agentSkill' }, (c) => register(record, 'agentSkill', c))
        .with({ kind: 'agentInstructions' }, (c) =>
          register(record, 'agentInstructions', c)
        )
        .with({ kind: 'mcpServer' }, (c) => register(record, 'mcpServer', c))
        .with({ kind: 'theme' }, (c) => registerThemeContribution(record, c))
        .exhaustive();
    }
  };

  const bindHandlerStyleSlots = async (
    record: PackageRecord,
    active: ActiveState
  ) => {
    for (const contribution of record.manifest.contributions) {
      if (contribution.kind !== 'styleSlot' || !contribution.handler) continue;
      if (
        !isContributionEnabled(contribution, record.enabled, services.platform)
      ) {
        continue;
      }
      const handler: unknown = active.module.handlers[contribution.handler];
      if (typeof handler !== 'function') {
        health.fail(record, 'CONTRACT_VIOLATION', undefined, contribution.id);
        continue;
      }
      const tokensOf = handler as StyleSlotTokens;
      const result = await settle(
        () => tokensOf(active.host, { slot: contribution.slot }),
        HOST_TIME_CAP_MS
      );
      if (record.active !== active) return;
      if (!result.ok || !isTokenMap(result.value)) {
        health.fail(
          record,
          result.ok ? 'CONTRACT_VIOLATION' : 'HANDLER_THREW',
          result.ok ? undefined : result.error,
          contribution.id
        );
        continue;
      }
      const tokens = result.value;
      runWithOwner(active.owner, () =>
        bindStyleTokens(record, contribution, tokens, active.scope)
      );
    }
  };

  return { registerManifestRows, bindHandlerStyleSlots };
}

type StyleSlotTokens = (host: Host, context: { slot: string }) => unknown;

function isTokenMap(
  value: unknown
): value is Readonly<Record<string, string | undefined>> {
  if (typeof value !== 'object' || value === null || Array.isArray(value))
    return false;
  return Object.values(value).every(
    (v) => v === undefined || typeof v === 'string'
  );
}
