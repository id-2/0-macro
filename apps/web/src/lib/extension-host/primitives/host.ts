/**
 * The web extension host: enablement per profile, activation by event with a
 * lazily loaded module, register and unregister for all nine kinds, error
 * isolation and health. No JSX; views read it through the context.
 */
import { fireAndForget } from '@core/util/fireAndForget';
import {
  type Component,
  createEffect,
  createRoot,
  createSignal,
  getOwner,
  on,
  untrack,
} from 'solid-js';
import { createStore, reconcile } from 'solid-js/store';
import { match } from 'ts-pattern';
import type {
  CommandSink,
  ExtensionHostServices,
  HealthTransition,
} from '../context/contracts';
import { canonicalJson, matchesAnswerSchema } from '../core/answer-schema';
import {
  createDisposalScope,
  type DisposalScope,
} from '../core/disposal-scope';
import {
  agentToolName,
  enablementBlocker,
  HOST_TIME_CAP_MS,
  identityKey,
  isContributionEnabled,
  isHostEventTopic,
  missingGrants,
  missingHandlers,
  recordError,
  sameEnabledParts,
} from '../core/rules';
import {
  CONTRIBUTION_KINDS,
  type Contribution,
  type ContributionKind,
  type ContributionOf,
  type DeactivationReason,
  type EffectiveSet,
  type EnabledPackage,
  type ExtensionEntry,
  type ExtensionErrorCode,
  type ExtensionHealth,
  type ExtensionModule,
  type ExtensionRuntimeState,
  type Host,
  type HostEvent,
  type HostEventMap,
  type HostEventTopic,
  type HostManifest,
  type ObjectRef,
  type ObjectType,
  type PackageId,
  type RegistrationCounts,
} from '../core/types';
import { CARD_ANSWER_NAMESPACE, uuidV5 } from '../core/uuid-v5';
import { authorize, type BrokerScope, postBrokeredCardAnswer } from './broker';
import { createHostEventBus, type HostEventBus } from './event-bus';
import { HostCallError } from './host-call-error';
import { createPackageHost } from './package-host';
import {
  createExtensionRegistries,
  type ExtensionRegistries,
  type RegistryRow,
} from './registries';
import { settle } from './settle';

/** What package code receives: the SDK's `Host`, built per activation. */
export type PackageHost = Host;

export type ActivationEvent =
  | `onPanel:${string}`
  | `onCommand:${string}`
  | `onObjectAction:${string}`
  | `onSettingsPage:${string}`
  | `onChatCard:${string}`
  | `onEvent:${HostEventTopic}`
  | 'onEnabled';

type ActiveState = {
  module: ExtensionModule;
  scope: DisposalScope;
  disposeRoot: () => void;
  host: PackageHost;
};

type PackageRecord = {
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

/** What a chat card passes to `submitCardAnswer` (contract section 11). */
export type CardAnswerRequest = {
  sessionId: string;
  turn: number;
  cardId: string;
  value: unknown;
};

export type ExtensionHost = {
  health(id: PackageId): ExtensionHealth | undefined;
  allHealth(): readonly ExtensionHealth[];
  stats(): { loadedChunks: readonly PackageId[]; liveRegistrations: number };
  registries: Pick<ExtensionRegistries, 'rows'>;
  /** True until the first effective set settles or while an apply is running. */
  enablementPending?: () => boolean;
  /** Fire an activation event. Resolves true when the package is active. */
  ensureActive(id: PackageId, event: ActivationEvent): Promise<boolean>;
  deactivate(id: PackageId, reason: DeactivationReason): Promise<void>;
  /** Clears `suspended` after the user re-enables the package. */
  resume(id: PackageId): void;
  runCommand(key: string): Promise<void>;
  runObjectAction(key: string, objects: readonly ObjectRef[]): Promise<void>;
  /** Loads the module if needed and returns the rendered handler. */
  loadComponent<P extends Record<string, unknown>>(
    key: string
  ): Promise<Component<P> | undefined>;
  /** The SDK `Host` of an active package, for rendered contributions. */
  packageHost(id: PackageId): Host | undefined;
  /**
   * Validates `request.value` against the card's `answerSchema` and posts one
   * `AgentAction::Prompt` with host marker and deterministic UUIDv5 action id
   * (contract section 11).
   */
  submitCardAnswer(key: string, request: CardAnswerRequest): Promise<void>;
  reportRenderError(key: string, error: unknown): void;
  emit<T extends HostEventTopic>(topic: T, event: HostEventMap[T]): void;
  sidePanelsFor(type: ObjectType): readonly RegistryRow<'panel'>[];
  objectActionsFor(
    objects: readonly ObjectRef[]
  ): readonly RegistryRow<'objectAction'>[];
  /** Chat card for a tool call name `ext__<package>__<tool>`, if one is registered. */
  chatCardFor(toolName: string): RegistryRow<'chatCard'> | undefined;
  translate(key: string, messageKey: string): string;
  /** Test and diagnostics only: listeners on the in-tab bus. */
  busListeners(): number;
  dispose(): Promise<void>;
};

function zeroCounts(): RegistrationCounts {
  const counts = { disposers: 0 } as RegistrationCounts;
  for (const kind of CONTRIBUTION_KINDS) counts[kind] = 0;
  return counts;
}

function rowKey(packageId: PackageId, contributionId: string): string {
  return `${packageId}/${contributionId}`;
}

function splitKey(key: string): {
  packageId: PackageId;
  contributionId: string;
} {
  const slash = key.lastIndexOf('/');
  return {
    packageId: key.slice(0, slash),
    contributionId: key.slice(slash + 1),
  };
}

/**
 * Creates the host. Call under a Solid owner; the host follows the effective
 * set reactively and releases everything when `dispose` runs.
 */
export function createExtensionHost(
  services: ExtensionHostServices
): ExtensionHost {
  const now = services.now ?? (() => Date.now());
  const registries = createExtensionRegistries();
  const records = new Map<PackageId, PackageRecord>();
  const [healthState, setHealthState] = createStore<
    Record<PackageId, ExtensionHealth>
  >({});
  const owner = getOwner();
  let generation = 0;
  let appliedIdentity: string | undefined;

  const submittedAnswers = new Set<string>();
  const feed = services.notifications;
  const sessionFeed = services.sessionUpdates;
  const bus: HostEventBus = createHostEventBus({
    ...(feed
      ? {
          'notification.received': (emit) =>
            feed.subscribe((n) =>
              emit({ notificationId: n.id, entityId: n.entityId })
            ),
        }
      : {}),
    ...(sessionFeed
      ? {
          'session.updated': (emit) => sessionFeed.subscribe((u) => emit(u)),
        }
      : {}),
  });

  const manifestOf = (id: PackageId) =>
    services.manifests.find((m) => m.id === id);

  // ------------------------------------------------------------------ health

  const counts = (id: PackageId): RegistrationCounts => {
    const result = zeroCounts();
    for (const kind of CONTRIBUTION_KINDS) {
      result[kind] = registries.countFor(id, kind);
    }
    const record = records.get(id);
    result.disposers =
      (record?.scope.size() ?? 0) + (record?.active?.scope.size() ?? 0);
    return result;
  };

  const setHealth = (
    id: PackageId,
    version: string,
    patch: Partial<ExtensionHealth> & { state?: ExtensionRuntimeState }
  ) => {
    const previous: ExtensionHealth | undefined = untrack(
      () => healthState[id]
    );
    const base: Omit<ExtensionHealth, 'registrations'> = previous ?? {
      id,
      version,
      state: 'disabled',
      chunkLoaded: false,
      errorCount: 0,
      restartPending: false,
    };
    const next: ExtensionHealth = {
      ...base,
      id,
      version,
      ...patch,
      registrations: counts(id),
    };
    setHealthState(id, reconcile(next));
    if (patch.state && patch.state !== previous?.state) {
      const profileId = records.get(id)?.profileId ?? '';
      const transition: HealthTransition = {
        id,
        version,
        profileId,
        state: patch.state,
        errorCode: patch.lastErrorCode,
      };
      services.health?.report(transition);
    }
  };

  const refreshCounts = (id: PackageId) => {
    const current = untrack(() => healthState[id]);
    if (current) setHealthState(id, 'registrations', reconcile(counts(id)));
  };

  const fail = (
    record: PackageRecord,
    code: ExtensionErrorCode,
    error: unknown,
    contributionId = ''
  ): boolean => {
    services.reportError?.(error ?? new Error(code), {
      surface: 'extension',
      extensionId: record.manifest.id,
      code,
      contributionId,
    });
    const budget = recordError(record.errors, now());
    record.errors = budget.history;
    const errorCount =
      (untrack(() => healthState[record.manifest.id])?.errorCount ?? 0) + 1;
    setHealth(record.manifest.id, record.manifest.version, {
      errorCount,
      lastErrorCode: code,
    });
    return budget.limitReached;
  };

  // ------------------------------------------------------------ registration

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
      refreshCounts(record.manifest.id);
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
      run: () => fireAndForget(runCommandSafe(key), 'extension-host'),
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
          deliver(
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

  /** Registers every eligible contribution from manifest data. No package code runs. */
  const registerManifestRows = (record: PackageRecord) => {
    for (const contribution of record.manifest.contributions) {
      if (
        !isContributionEnabled(contribution, record.enabled, services.platform)
      ) {
        continue;
      }
      match(contribution as Contribution)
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
        .with({ kind: 'styleSlot' }, (c) => register(record, 'styleSlot', c))
        .with({ kind: 'sidebarGroup' }, (c) =>
          register(record, 'sidebarGroup', c)
        )
        .exhaustive();
    }
  };

  // ------------------------------------------------------------- enablement

  const enable = (pkg: EnabledPackage, profileId: string) => {
    const manifest = manifestOf(pkg.id);
    const entry = services.entries.find(
      (e) => e.id === pkg.id && e.version === pkg.version
    );
    if (!manifest || !entry || manifest.version !== pkg.version) {
      setHealth(pkg.id, pkg.version, {
        state: 'failed',
        lastErrorCode: 'ENTRY_MISSING',
        restartPending: true,
      });
      return;
    }
    const blocker = enablementBlocker(manifest, services.platform);
    if (blocker) {
      setHealth(pkg.id, pkg.version, {
        state: 'disabled',
        lastErrorCode: blocker,
      });
      return;
    }
    if (missingGrants(manifest, pkg).length > 0) {
      setHealth(pkg.id, pkg.version, {
        state: 'disabled',
        lastErrorCode: 'PERMISSION_DENIED',
      });
      return;
    }
    createRoot((disposeRoot) => {
      const record: PackageRecord = {
        manifest,
        enabled: pkg,
        entry,
        profileId,
        generation: ++generation,
        scope: createDisposalScope(),
        disposeRoot,
        errors: [],
      };
      records.set(pkg.id, record);
      registerManifestRows(record);
      setHealth(pkg.id, pkg.version, {
        state: 'enabled',
        restartPending: false,
        lastErrorCode: undefined,
      });
    }, owner);
    if (manifest.activation?.mode === 'on-enabled') {
      fireAndForget(ensureActive(pkg.id, 'onEnabled'), 'extension-host');
    }
  };

  /** Runs `deactivate`, disposes the active scope and root. Manifest rows stay. */
  const stopActive = async (record: PackageRecord) => {
    const active = record.active;
    if (!active) return;
    record.active = undefined;
    record.activation = undefined;
    setHealth(record.manifest.id, record.manifest.version, {
      state: 'deactivating',
    });
    const deactivate = active.module.deactivate;
    if (deactivate) {
      const result = await settle(
        () => deactivate(active.host),
        HOST_TIME_CAP_MS
      );
      if (!result.ok) fail(record, 'DISPOSE_THREW', result.error);
    }
    for (const error of active.scope.dispose()) {
      fail(record, 'DISPOSE_THREW', error.error);
    }
    active.disposeRoot();
  };

  /** Removes everything of a package; asserts zero and repairs a defect. */
  const disable = async (
    id: PackageId,
    reason: DeactivationReason,
    finalState: ExtensionRuntimeState = 'disabled'
  ) => {
    const record = records.get(id);
    if (!record) return;
    record.generation = ++generation;
    await stopActive(record);
    for (const error of record.scope.dispose()) {
      fail(record, 'DISPOSE_THREW', error.error);
    }
    record.disposeRoot();
    records.delete(id);
    const leftovers = registries.purge(id);
    if (leftovers > 0) {
      services.reportError?.(new Error('extension registrations leaked'), {
        surface: 'extension',
        extensionId: id,
        code: 'DISPOSE_THREW',
        reason,
      });
    }
    setHealth(id, record.manifest.version, {
      state: finalState,
      lastErrorCode:
        leftovers > 0
          ? 'DISPOSE_THREW'
          : untrack(() => healthState[id])?.lastErrorCode,
    });
  };

  // -------------------------------------------------------------- activation

  const activate = async (record: PackageRecord): Promise<boolean> => {
    const id = record.manifest.id;
    const startedGeneration = record.generation;
    const started = now();
    setHealth(id, record.manifest.version, { state: 'loading' });

    const loaded = await settle(() => record.entry.load(), HOST_TIME_CAP_MS);
    if (record.generation !== startedGeneration || !records.has(id))
      return false;
    if (!loaded.ok) {
      record.activation = undefined; // the next use retries the import
      fail(record, 'CHUNK_LOAD_FAILED', loaded.error);
      setHealth(id, record.manifest.version, { state: 'failed' });
      return false;
    }
    setHealth(id, record.manifest.version, { chunkLoaded: true });
    const module = loaded.value.default;
    if (
      missingHandlers(record.manifest, module, (c) =>
        isContributionEnabled(c, record.enabled, services.platform)
      ).length > 0
    ) {
      fail(record, 'CONTRACT_VIOLATION', undefined);
      setHealth(id, record.manifest.version, { state: 'failed' });
      return false;
    }

    const scope = createDisposalScope();
    let disposeRoot = () => {};
    createRoot((dispose) => {
      disposeRoot = dispose;
    }, owner);
    const host: PackageHost = createPackageHost({
      manifest: record.manifest,
      packagePolicy: services.packagePolicy,
      installId: record.enabled.installId,
      profileId: record.profileId,
      locale: services.locale?.() ?? 'en',
      signal: scope.signal,
      granted: () => record.enabled.grantedCapabilities,
      translate: (key, params) =>
        services.translate(record.manifest.locales.namespace, key, params),
      open: async (contributionId) => {
        services.openPanel?.(id, contributionId);
      },
      openBeside: services.openBeside,
      toast: services.toast,
      log: (level, code) =>
        level === 'error'
          ? services.reportError?.(new Error(code), {
              surface: 'extension',
              extensionId: id,
              code,
            })
          : undefined,
      transport: services.transport,
      storedSetting: (key) => services.settings?.get(id, key),
      saveSetting: services.settings?.set
        ? (key, value) => services.settings!.set!(id, key, value)
        : undefined,
      onDispose: (key, dispose) => scope.add(key, dispose),
    });

    const activateFn = module.activate;
    if (activateFn) {
      const result = await settle(() => activateFn(host), HOST_TIME_CAP_MS);
      if (!result.ok) {
        scope.dispose();
        disposeRoot();
        if (record.generation !== startedGeneration) return false;
        fail(
          record,
          result.timeout ? 'ACTIVATE_TIMEOUT' : 'ACTIVATE_THREW',
          result.error
        );
        setHealth(id, record.manifest.version, { state: 'failed' });
        return false;
      }
    }
    if (record.generation !== startedGeneration || !records.has(id)) {
      scope.dispose();
      disposeRoot();
      return false;
    }
    record.active = { module, scope, disposeRoot, host };
    setHealth(id, record.manifest.version, {
      state: 'active',
      activationMs: now() - started,
    });
    return true;
  };

  const ensureActive = (
    id: PackageId,
    _event: ActivationEvent
  ): Promise<boolean> => {
    const record = records.get(id);
    if (!record) return Promise.resolve(false);
    if (record.active) return Promise.resolve(true);
    const state = untrack(() => healthState[id])?.state;
    if (state === 'suspended' || state === 'deactivating')
      return Promise.resolve(false);
    if (
      state === 'failed' &&
      untrack(() => healthState[id])?.lastErrorCode !== 'CHUNK_LOAD_FAILED'
    ) {
      return Promise.resolve(false);
    }
    record.activation ??= activate(record);
    return record.activation;
  };

  const suspendIfNeeded = async (
    record: PackageRecord,
    limitReached: boolean
  ) => {
    if (!limitReached) return;
    await disable(record.manifest.id, 'error-limit', 'suspended');
  };

  /** Runs one handler of an active package in isolation. */
  const runHandler = async <A extends unknown[]>(
    key: string,
    event: ActivationEvent,
    args: (host: PackageHost) => A
  ): Promise<void> => {
    const { packageId, contributionId } = splitKey(key);
    const initialRecord = records.get(packageId);
    if (!initialRecord) return;
    const initialContribution = initialRecord.manifest.contributions.find(
      (c) => c.id === contributionId
    );
    if (
      initialContribution &&
      !isContributionEnabled(
        initialContribution,
        initialRecord.enabled,
        services.platform
      )
    ) {
      return;
    }
    if (!(await ensureActive(packageId, event))) return;
    const record = records.get(packageId);
    const active = record?.active;
    if (!record || !active) return;
    const contribution = record.manifest.contributions.find(
      (c) => c.id === contributionId
    );
    if (
      contribution &&
      !isContributionEnabled(contribution, record.enabled, services.platform)
    ) {
      return;
    }
    const handlerName =
      contribution && 'handler' in contribution
        ? contribution.handler
        : undefined;
    const handler = handlerName
      ? active.module.handlers[handlerName]
      : undefined;
    if (typeof handler !== 'function') {
      await suspendIfNeeded(
        record,
        fail(record, 'CONTRACT_VIOLATION', undefined, contributionId)
      );
      return;
    }
    const result = await settle(
      () => (handler as unknown as (...a: A) => unknown)(...args(active.host)),
      HOST_TIME_CAP_MS
    );
    if (result.ok || record.active !== active) return;
    const code = result.timeout ? 'HANDLER_TIMEOUT' : 'HANDLER_THREW';
    await suspendIfNeeded(
      record,
      fail(record, code, result.error, contributionId)
    );
  };

  const runCommandSafe = (key: string) =>
    runHandler(key, `onCommand:${splitKey(key).contributionId}`, (host) => [
      host,
    ]);

  const deliver = async (
    id: PackageId,
    registeredGeneration: number,
    contribution: ContributionOf<'eventHandler'>,
    topic: HostEventTopic,
    event: unknown
  ) => {
    const record = records.get(id);
    if (!record || record.generation !== registeredGeneration) return;
    const hostEvent = toHostEvent(topic, event);
    await runHandler(
      rowKey(id, contribution.id),
      `onEvent:${topic}`,
      (host) => [host, hostEvent]
    );
  };

  // The SDK's `HostEvent`: `eventId` is stable per source event so a handler
  // can dedupe; in-tab topics without an id get one per emission.
  let localEventSeq = 0;
  const toHostEvent = (topic: HostEventTopic, event: unknown): HostEvent => {
    const payload = (event ?? {}) as Record<string, unknown>;
    const sourceId =
      topic === 'notification.received' &&
      typeof payload.notificationId === 'string'
        ? payload.notificationId
        : `${now()}-${++localEventSeq}`;
    let subject: ObjectRef | undefined;
    if (topic === 'session.updated' && typeof payload.sessionId === 'string') {
      subject = { type: 'agent-session', id: payload.sessionId, title: '' };
    } else if (
      topic === 'object.opened' &&
      typeof payload.type === 'string' &&
      typeof payload.id === 'string'
    ) {
      subject = {
        type: payload.type as ObjectType,
        id: payload.id,
        title: typeof payload.title === 'string' ? payload.title : '',
      };
    }
    return {
      eventId: `${topic}:${sourceId}`,
      name: topic,
      occurredAt: new Date(now()).toISOString(),
      ...(subject ? { subject } : {}),
      payload,
    };
  };

  const submitCardAnswer = async (
    key: string,
    request: CardAnswerRequest
  ): Promise<void> => {
    const { packageId, contributionId } = splitKey(key);
    const record = records.get(packageId);
    if (!record || record.scope.signal.aborted)
      throw new HostCallError('deactivated');
    if (services.protectedSurface?.()) throw new HostCallError('forbidden');
    const contribution = record.manifest.contributions.find(
      (c): c is ContributionOf<'chatCard'> =>
        c.kind === 'chatCard' && c.id === contributionId
    );
    if (
      !contribution ||
      !isContributionEnabled(contribution, record.enabled, services.platform) ||
      contribution.answerSchema === undefined
    ) {
      throw new HostCallError('invalid_input');
    }
    if (!matchesAnswerSchema(contribution.answerSchema, request.value)) {
      throw new HostCallError('invalid_input');
    }
    const scope: BrokerScope = {
      packagePolicy: services.packagePolicy,
      context: {
        packageId: record.manifest.id,
        version: record.manifest.version,
        profileId: record.profileId,
        installId: record.enabled.installId,
        locale: services.locale?.() ?? 'en',
        signal: record.scope.signal,
      },
      declared: new Set(record.manifest.permissions.map((p) => p.capability)),
      granted: () => new Set(record.enabled.grantedCapabilities),
    };
    authorize(scope, 'sessions.write');
    if (!services.transport) throw new HostCallError('host_unavailable');
    const actionId = uuidV5(
      `${request.sessionId}:${request.turn}:${request.cardId}`,
      CARD_ANSWER_NAMESPACE
    );
    if (submittedAnswers.has(actionId))
      throw new HostCallError('idempotency_key_reused');
    const prompt = `Card ${request.cardId} answered: ${canonicalJson(request.value)}`;
    try {
      await postBrokeredCardAnswer(scope, services.transport, {
        sessionId: request.sessionId,
        actionId,
        prompt,
      });
      submittedAnswers.add(actionId);
    } catch (error) {
      if (
        error instanceof HostCallError &&
        (error.code as string) === 'idempotency_key_reused'
      ) {
        submittedAnswers.add(actionId);
      }
      throw error;
    }
  };

  // ----------------------------------------------------------- effective set

  const applySet = async (set: EffectiveSet) => {
    const key = identityKey(set.identity);
    if (appliedIdentity !== undefined && appliedIdentity !== key) {
      // No registration of the previous identity survives a switch.
      await Promise.all(
        [...records.keys()].map((id) => disable(id, 'profile-switched'))
      );
      setHealthState(reconcile({}));
    }
    appliedIdentity = key;
    const wanted = new Map(set.packages.map((p) => [p.id, p]));

    for (const current of Object.values(untrack(() => healthState))) {
      if (current.state !== 'suspended') continue;
      const next = wanted.get(current.id);
      if (!next || next.version !== current.version) {
        setHealth(current.id, current.version, {
          state: 'disabled',
          errorCount: 0,
          lastErrorCode: undefined,
        });
      }
    }

    for (const [id, record] of [...records]) {
      const next = wanted.get(id);
      if (!next) {
        await disable(id, 'disabled');
      } else if (
        next.version !== record.enabled.version ||
        (services.packagePolicy &&
          next.installId !== record.enabled.installId) ||
        !sameEnabledParts(record.enabled.enabledParts, next.enabledParts)
      ) {
        // A reinstall, version change, or part change replaces the active
        // registrations cleanly before re-enabling below.
        await disable(id, 'updated');
      } else if (missingGrants(record.manifest, next).length > 0) {
        await disable(id, 'permission-revoked');
        setHealth(id, next.version, { lastErrorCode: 'PERMISSION_DENIED' });
      } else {
        record.enabled = next;
      }
    }
    for (const pkg of set.packages) {
      if (records.has(pkg.id)) continue;
      if (untrack(() => healthState[pkg.id])?.state === 'suspended') continue;
      enable(pkg, set.identity.profileId);
    }
  };

  const [applyingCount, setApplyingCount] = createSignal(0);
  let applying: Promise<void> = Promise.resolve();
  const enqueueApply = async (previous: Promise<void>, set: EffectiveSet) => {
    try {
      await previous;
      await applySet(set);
    } finally {
      setApplyingCount((n) => Math.max(0, n - 1));
    }
  };
  createEffect(
    on(services.enablement.effectiveSet, (state) => {
      if (state.status !== 'ready') return;
      setApplyingCount((n) => n + 1);
      // Serialize: a profile switch waits for the previous apply to finish.
      applying = enqueueApply(applying, state.set);
    })
  );

  // ------------------------------------------------------------------ public

  const sortedRows = <K extends ContributionKind>(kind: K) =>
    registries.rows(kind);

  return {
    health: (id) => healthState[id],
    allHealth: () => Object.values(healthState),
    stats: () => ({
      loadedChunks: Object.values(healthState)
        .filter((h) => h.chunkLoaded)
        .map((h) => h.id),
      liveRegistrations: registries.total(),
    }),
    registries: { rows: (kind) => registries.rows(kind) },
    enablementPending: () =>
      services.enablement.effectiveSet().status === 'pending' ||
      applyingCount() > 0,
    ensureActive,
    deactivate: async (id, reason) => {
      if (reason === 'disabled') return disable(id, reason);
      const record = records.get(id);
      if (!record) return;
      await stopActive(record);
      setHealth(id, record.manifest.version, { state: 'enabled' });
    },
    resume: (id) => {
      const currentHealth = untrack(() => healthState[id]);
      if (currentHealth?.state !== 'suspended') return;
      const existing = records.get(id);
      if (existing) existing.errors = [];
      setHealth(id, currentHealth.version, {
        state: 'disabled',
        errorCount: 0,
        lastErrorCode: undefined,
      });
      const current = untrack(services.enablement.effectiveSet);
      if (current.status === 'ready') {
        const pkg = current.set.packages.find((p) => p.id === id);
        if (pkg) enable(pkg, current.set.identity.profileId);
      }
    },
    runCommand: runCommandSafe,
    runObjectAction: (key, objects) =>
      runHandler(
        key,
        `onObjectAction:${splitKey(key).contributionId}`,
        (host) => [host, [...objects]]
      ),
    loadComponent: async <P extends Record<string, unknown>>(key: string) => {
      const { packageId, contributionId } = splitKey(key);
      const initialRecord = records.get(packageId);
      const initialContribution = initialRecord?.manifest.contributions.find(
        (c) => c.id === contributionId
      );
      if (
        !initialRecord ||
        !initialContribution ||
        !isContributionEnabled(
          initialContribution,
          initialRecord.enabled,
          services.platform
        )
      ) {
        return undefined;
      }
      if (!(await ensureActive(packageId, `onPanel:${contributionId}`)))
        return undefined;
      const record = records.get(packageId);
      const contribution = record?.manifest.contributions.find(
        (c) => c.id === contributionId
      );
      if (
        !record ||
        !contribution ||
        !isContributionEnabled(contribution, record.enabled, services.platform)
      ) {
        return undefined;
      }
      const name =
        contribution && 'handler' in contribution
          ? contribution.handler
          : undefined;
      const handler = name ? record?.active?.module.handlers[name] : undefined;
      return typeof handler === 'function'
        ? (handler as unknown as Component<P>)
        : undefined;
    },
    packageHost: (id) => records.get(id)?.active?.host,
    submitCardAnswer,
    reportRenderError: (key, error) => {
      const { packageId, contributionId } = splitKey(key);
      const record = records.get(packageId);
      if (!record) return;
      fireAndForget(
        suspendIfNeeded(
          record,
          fail(record, 'RENDER_THREW', error, contributionId)
        ),
        'extension-host'
      );
    },
    emit: (topic, event) => bus.emit(topic, event),
    sidePanelsFor: (type) =>
      sortedRows('panel').filter(
        (row) =>
          row.contribution.placement === 'side-panel' &&
          (row.contribution.objectTypes ?? []).includes(type)
      ),
    objectActionsFor: (objects) => {
      if (objects.length === 0) return [];
      return sortedRows('objectAction').filter((row) => {
        const c = row.contribution;
        if (c.selection === 'single' && objects.length !== 1) return false;
        return objects.every((o) => c.objectTypes.includes(o.type));
      });
    },
    chatCardFor: (toolName) =>
      sortedRows('chatCard').find(
        (row) =>
          agentToolName(row.packageId, row.contribution.tool) === toolName
      ),
    translate: (key, messageKey) => {
      const { packageId } = splitKey(key);
      const namespace = manifestOf(packageId)?.locales.namespace ?? '';
      return services.translate(namespace, messageKey);
    },
    busListeners: () => bus.listenerCount(),
    dispose: async () => {
      await applying;
      await Promise.all(
        [...records.keys()].map((id) => disable(id, 'disabled'))
      );
    },
  };
}
