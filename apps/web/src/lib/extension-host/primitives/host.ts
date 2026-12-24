/**
 * The web extension host: enablement per profile, activation by event with a
 * lazily loaded module, register and unregister for every contribution kind,
 * error isolation and health. No JSX; views read it through the context.
 *
 * Registration lives in `registration.ts`, health and the error budget in
 * `health.ts`, chat card answers in `card-answers.ts`.
 */
import { fireAndForget } from '@core/util/fireAndForget';
import type {
  BackgroundTaskHandler,
  ComposerRole,
  ComposerSourceRequest,
  ComposerSourceRow,
  DocumentFormat,
  ObjectRef,
  SidebarGroupProjection,
  SidebarTarget,
  TaskRun,
} from '@rox-one/extension-sdk';
import {
  type Component,
  createEffect,
  createRoot,
  createSignal,
  getOwner,
  on,
  untrack,
} from 'solid-js';
import { reconcile } from 'solid-js/store';
import type { ExtensionHostServices } from '../context/contracts';
import { createDisposalScope } from '../core/disposal-scope';
import {
  agentToolName,
  enablementBlocker,
  HOST_TIME_CAP_MS,
  identityKey,
  isContributionEnabled,
  missingGrants,
  missingHandlers,
  sameEnabledParts,
  TASK_RUN_CAP_MS,
} from '../core/rules';
import type {
  ContributionKind,
  ContributionOf,
  DeactivationReason,
  EffectiveSet,
  EnabledPackage,
  ExtensionHealth,
  ExtensionRuntimeState,
  Host,
  HostEvent,
  HostEventMap,
  HostEventTopic,
  HostManifest,
  ObjectType,
  PackageId,
  RuntimeExtensionEntry,
} from '../core/types';
import { type CardAnswerRequest, createCardAnswers } from './card-answers';
import { parseComposerRows } from './composer-sources';
import { createHostEventBus, type HostEventBus } from './event-bus';
import { createHostHealth } from './health';
import { createPackageHost } from './package-host';
import {
  type ActiveState,
  createRegistration,
  type PackageHost,
  type PackageRecord,
  rowKey,
  splitKey,
} from './registration';
import {
  createExtensionRegistries,
  type ExtensionRegistries,
  type RegistryRow,
} from './registries';
import { settle } from './settle';
import { createSidebarGroupRegistry } from './sidebar-groups';
import { createSlotRuntime, type SlotRuntime } from './slots';
import { createStyleSlotManager } from './style-slots';
import { createTaskRuns, type TaskExecutor } from './task-runs';

export type { CardAnswerRequest } from './card-answers';
export type { PackageHost } from './registration';

export type ActivationEvent =
  | `onPanel:${string}`
  | `onCommand:${string}`
  | `onObjectAction:${string}`
  | `onSettingsPage:${string}`
  | `onChatCard:${string}`
  | `onSidebarGroup:${string}`
  | `onComposerSource:${string}`
  | `onEvent:${HostEventTopic}`
  | 'onEnabled';

/** Groups and bulk actions enabled packages project onto one sidebar list. */
export type SidebarGroupResult = {
  groups: SidebarGroupProjection['groups'];
  bulkActions: NonNullable<SidebarGroupProjection['bulkActions']>;
};

const EMPTY_PROJECTION: SidebarGroupProjection = { groups: [] };

/** The `documentProvider` that opens one file type. */
export type DocumentProviderMatch = {
  row: RegistryRow<'documentProvider'>;
  format: DocumentFormat;
  /** The package holds `documents.write`. */
  canWrite: boolean;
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
  /**
   * Groups and bulk actions of enabled `sidebarGroup` contributions for one
   * list. Empty while the surfaces flag is off. A failing provider is left
   * out and charged to its package.
   */
  sidebarGroupsFor(
    target: SidebarTarget,
    items: readonly ObjectRef[]
  ): Promise<SidebarGroupResult>;
  /** `slot` places and `contentTransform` lists; empty while the surfaces flag is off. */
  slots: SlotRuntime;
  /**
   * The live `documentProvider` declaring `fileType`, the format it matched
   * and whether its package holds `documents.write`. Independent of the
   * surfaces flag: an enabled provider opens its documents with the flag off.
   */
  documentProviderFor(fileType: string): DocumentProviderMatch | undefined;
  /** Live `composerSource` rows of one menu, in key order; empty while the surfaces flag is off. */
  composerSourcesFor(
    role: ComposerRole
  ): readonly RegistryRow<'composerSource'>[];
  /**
   * Asks one source for rows. Never throws: a throw, a timeout or a bad
   * answer is charged to that contribution and returns `ok: false`.
   */
  queryComposerSource(
    key: string,
    request: ComposerSourceRequest
  ): Promise<{ ok: true; rows: readonly ComposerSourceRow[] } | { ok: false }>;
  /** Keys of `styleSlot` contributions whose tokens are on the screen now. */
  appliedStyleSlots(): readonly string[];
  translate(key: string, messageKey: string): string;
  /** Registers an external runtime extension entry and hot-enables it if active in the effective set. */
  registerRuntimeEntry(entry: RuntimeExtensionEntry): Promise<void>;
  /** Unregisters a runtime extension entry and hot-unloads it if currently enabled. */
  unregisterRuntimeEntry(id: PackageId, version?: string): Promise<void>;
  /** The on-demand `backgroundTask` run a package started under `key`. */
  taskRun(packageId: PackageId, key: string): TaskRun | undefined;
  watchTaskRun(
    packageId: PackageId,
    key: string,
    listener: (run: TaskRun) => void
  ): () => void;
  cancelTaskRun(packageId: PackageId, key: string): void;
  /** Test and diagnostics only: listeners on the in-tab bus. */
  busListeners(): number;
  dispose(): Promise<void>;
};

/**
 * Creates the host. Call under a Solid owner; the host follows the effective
 * set reactively and releases everything when `dispose` runs.
 */
export function createExtensionHost(
  services: ExtensionHostServices
): ExtensionHost {
  const now = services.now ?? (() => Date.now());
  const surfacesEnabled = services.surfacesEnabled ?? (() => false);
  const registries = createExtensionRegistries();
  const records = new Map<PackageId, PackageRecord>();
  const health = createHostHealth({ services, registries, records, now });
  const healthState = health.state;
  const setHealth = health.set;
  const fail = health.fail;
  const taskRuns = createTaskRuns();
  const styleSlots = services.styleSurface
    ? createStyleSlotManager(services.styleSurface)
    : undefined;
  const sidebarGroups = createSidebarGroupRegistry();
  const owner = getOwner();
  let generation = 0;
  let appliedIdentity: string | undefined;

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

  const runtimeEntries = new Map<string, RuntimeExtensionEntry>();
  const runtimeKey = (id: PackageId, version: string) => `${id}@${version}`;

  const resolveRuntimeEntry = (
    id: PackageId,
    version: string
  ): RuntimeExtensionEntry | undefined =>
    runtimeEntries.get(runtimeKey(id, version)) ??
    services.resolveEntry?.(id, version);

  const entryOf = (id: PackageId, version: string) =>
    resolveRuntimeEntry(id, version) ??
    services.entries.find((e) => e.id === id && e.version === version);

  const manifestOf = (
    id: PackageId,
    version?: string
  ): HostManifest | undefined => {
    const activeManifest = records.get(id)?.manifest;
    if (
      activeManifest &&
      (version === undefined || activeManifest.version === version)
    ) {
      return activeManifest;
    }
    if (version !== undefined) {
      const runtime = resolveRuntimeEntry(id, version);
      if (runtime?.manifest) return runtime.manifest;
    } else {
      for (const runtime of runtimeEntries.values()) {
        if (runtime.id === id && runtime.manifest) return runtime.manifest;
      }
    }
    return (
      (version !== undefined
        ? services.manifests.find((m) => m.id === id && m.version === version)
        : undefined) ?? services.manifests.find((m) => m.id === id)
    );
  };

  const registration = createRegistration({
    services,
    registries,
    health,
    bus,
    styleSlots,
    sidebarGroups,
    surfacesEnabled,
    runCommand: (key) => runCommandSafe(key),
    deliver: (...args) => deliver(...args),
    resolveSidebarGroup: (key, target, items) =>
      resolveSidebarGroup(key, target, items),
  });

  // ------------------------------------------------------------- enablement

  const enable = (pkg: EnabledPackage, profileId: string) => {
    const manifest = manifestOf(pkg.id, pkg.version);
    const entry = entryOf(pkg.id, pkg.version);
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
      registration.registerManifestRows(record);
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
    // Runs stop first: one that ends during `deactivate` must not count as done.
    taskRuns.cancelPackage(record.manifest.id);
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
    const leftovers = registries.purge(id) + sidebarGroups.purge(id);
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
        leftovers > 0 ? 'DISPOSE_THREW' : health.peek(id)?.lastErrorCode,
    });
  };

  // -------------------------------------------------------------- activation

  const activate = async (record: PackageRecord): Promise<boolean> => {
    const id = record.manifest.id;
    const startedGeneration = record.generation;
    const started = now();
    setHealth(id, record.manifest.version, { state: 'loading' });

    const scope = createDisposalScope();
    const abortLoadingScope = () => {
      scope.dispose();
    };
    record.scope.signal.addEventListener('abort', abortLoadingScope, {
      once: true,
    });
    const releaseLoadingWatcher = () => {
      record.scope.signal.removeEventListener('abort', abortLoadingScope);
    };

    const loaded = await settle(
      () => record.entry.load({ signal: scope.signal }),
      HOST_TIME_CAP_MS
    );
    if (record.generation !== startedGeneration || !records.has(id)) {
      releaseLoadingWatcher();
      scope.dispose();
      return false;
    }
    if (!loaded.ok) {
      releaseLoadingWatcher();
      scope.dispose();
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
      releaseLoadingWatcher();
      scope.dispose();
      fail(record, 'CONTRACT_VIOLATION', undefined);
      setHealth(id, record.manifest.version, { state: 'failed' });
      return false;
    }

    let disposeRoot = () => {};
    let activeOwner: ActiveState['owner'] = null;
    createRoot((dispose) => {
      disposeRoot = dispose;
      activeOwner = getOwner();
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
      createDocument: services.createDocument,
      createsFileTypes: record.manifest.contributions.flatMap((contribution) =>
        contribution.kind === 'documentProvider' &&
        contribution.capabilities.includes('create')
          ? contribution.formats.map((format) => format.fileType)
          : []
      ),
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
      tasks: taskRuns.forPackage(id, executeTask(id), scope.signal),
    });

    const activateFn = module.activate;
    if (activateFn) {
      const result = await settle(() => activateFn(host), HOST_TIME_CAP_MS);
      if (!result.ok) {
        releaseLoadingWatcher();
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
    releaseLoadingWatcher();
    if (record.generation !== startedGeneration || !records.has(id)) {
      scope.dispose();
      disposeRoot();
      return false;
    }
    const active: ActiveState = {
      module,
      scope,
      disposeRoot,
      host,
      owner: activeOwner,
    };
    record.active = active;
    setHealth(id, record.manifest.version, {
      state: 'active',
      activationMs: now() - started,
    });
    fireAndForget(
      registration.bindHandlerStyleSlots(record, active),
      'extension-host'
    );
    return true;
  };

  const ensureActive = (
    id: PackageId,
    _event: ActivationEvent
  ): Promise<boolean> => {
    const record = records.get(id);
    if (!record) return Promise.resolve(false);
    if (record.active) return Promise.resolve(true);
    const state = health.peek(id)?.state;
    if (state === 'suspended' || state === 'deactivating')
      return Promise.resolve(false);
    if (
      state === 'failed' &&
      health.peek(id)?.lastErrorCode !== 'CHUNK_LOAD_FAILED'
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

  /**
   * Runs one on-demand `backgroundTask` of an active package. Not under
   * `HOST_TIME_CAP_MS`: a run may take up to `TASK_RUN_CAP_MS`. A cancel is
   * not a package error; a timeout or a throw counts like any handler's.
   */
  const executeTask =
    (packageId: PackageId): TaskExecutor =>
    async (taskId, run) => {
      const record = records.get(packageId);
      const active = record?.active;
      const contribution = record?.manifest.contributions.find(
        (c) => c.kind === 'backgroundTask' && c.id === taskId
      );
      if (
        !record ||
        !active ||
        contribution?.kind !== 'backgroundTask' ||
        contribution.runsOn !== 'web' ||
        !isContributionEnabled(contribution, record.enabled, services.platform)
      )
        return { ok: false, reason: 'not_found' };
      // The grant and the local package policy, as for any host call.
      if (!contribution.requires.every((c) => active.host.permissions.has(c)))
        return { ok: false, reason: 'forbidden' };
      const handler = active.module.handlers[contribution.handler];
      if (typeof handler !== 'function')
        return { ok: false, reason: 'not_found' };
      const result = await settle(
        () => (handler as unknown as BackgroundTaskHandler)(active.host, run),
        Math.min(
          record.manifest.limits?.backgroundTaskTimeoutMs ?? TASK_RUN_CAP_MS,
          TASK_RUN_CAP_MS
        )
      );
      if (result.ok) return { ok: true, result: result.value };
      const reason = result.timeout ? 'timeout' : 'threw';
      if (run.signal.aborted || record.active !== active)
        return { ok: false, reason };
      await suspendIfNeeded(
        record,
        fail(
          record,
          result.timeout ? 'HANDLER_TIMEOUT' : 'HANDLER_THREW',
          result.error,
          taskId
        )
      );
      return { ok: false, reason };
    };

  /** Runs one handler of an active package in isolation. */
  const runHandler = async <A extends unknown[]>(
    key: string,
    event: ActivationEvent,
    args: (host: PackageHost) => A
  ): Promise<{ ok: true; value: unknown } | { ok: false }> => {
    const { packageId, contributionId } = splitKey(key);
    const initialRecord = records.get(packageId);
    if (!initialRecord) return { ok: false };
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
      return { ok: false };
    }
    if (!(await ensureActive(packageId, event))) return { ok: false };
    const record = records.get(packageId);
    const active = record?.active;
    if (!record || !active) return { ok: false };
    const contribution = record.manifest.contributions.find(
      (c) => c.id === contributionId
    );
    if (
      contribution &&
      !isContributionEnabled(contribution, record.enabled, services.platform)
    ) {
      return { ok: false };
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
      return { ok: false };
    }
    const result = await settle(
      () => (handler as unknown as (...a: A) => unknown)(...args(active.host)),
      HOST_TIME_CAP_MS
    );
    if (result.ok) return result;
    if (record.active !== active) return { ok: false };
    const code = result.timeout ? 'HANDLER_TIMEOUT' : 'HANDLER_THREW';
    await suspendIfNeeded(
      record,
      fail(record, code, result.error, contributionId)
    );
    return { ok: false };
  };

  const runCommandSafe = async (key: string) => {
    await runHandler(
      key,
      `onCommand:${splitKey(key).contributionId}`,
      (host) => [host]
    );
  };

  const resolveSidebarGroup = async (
    key: string,
    target: SidebarTarget,
    items: readonly ObjectRef[]
  ): Promise<SidebarGroupProjection> => {
    const { packageId, contributionId } = splitKey(key);
    const result = await runHandler(
      key,
      `onSidebarGroup:${contributionId}`,
      (host) => [host, { target, items }]
    );
    if (!result.ok) return EMPTY_PROJECTION;
    if (isProjection(result.value)) return result.value;
    const record = records.get(packageId);
    if (record) {
      await suspendIfNeeded(
        record,
        fail(record, 'CONTRACT_VIOLATION', undefined, contributionId)
      );
    }
    return EMPTY_PROJECTION;
  };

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

  const submitCardAnswer = createCardAnswers({ services, records });

  // ----------------------------------------------------------- effective set

  const applySet = async (set: EffectiveSet) => {
    const key = identityKey(set.identity);
    if (appliedIdentity !== undefined && appliedIdentity !== key) {
      // No registration of the previous identity survives a switch.
      await Promise.all(
        [...records.keys()].map((id) => disable(id, 'profile-switched'))
      );
      health.setState(reconcile({}));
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
      if (health.peek(pkg.id)?.state === 'suspended') continue;
      enable(pkg, set.identity.profileId);
    }
  };

  const [applyingCount, setApplyingCount] = createSignal(0);
  let applying: Promise<void> = Promise.resolve();
  const enqueueApply = async (work: () => Promise<void>): Promise<void> => {
    const previous = applying;
    let release = () => {};
    applying = new Promise<void>((resolve) => {
      release = resolve;
    });
    setApplyingCount((n) => n + 1);
    try {
      await previous;
      await work();
    } finally {
      setApplyingCount((n) => Math.max(0, n - 1));
      release();
    }
  };

  createEffect(
    on(services.enablement.effectiveSet, (state) => {
      if (state.status !== 'ready') return;
      // Serialize: a profile switch waits for the previous apply to finish.
      fireAndForget(
        enqueueApply(() => applySet(state.set)),
        'extension-host'
      );
    })
  );

  // ------------------------------------------------------------------ public

  const sortedRows = <K extends ContributionKind>(kind: K) =>
    registries.rows(kind);
  const slotRuntime = createSlotRuntime({
    services,
    registries,
    health,
    records,
    surfacesEnabled,
    now,
  });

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
      const currentHealth = health.peek(id);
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
    runObjectAction: async (key, objects) => {
      await runHandler(
        key,
        `onObjectAction:${splitKey(key).contributionId}`,
        (host) => [host, [...objects]]
      );
    },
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
    documentProviderFor: (fileType) => {
      // Not behind `surfacesEnabled`: a document provider is a stable surface.
      // The manifest check keeps one provider per file type in a profile.
      for (const row of sortedRows('documentProvider')) {
        const format = row.contribution.formats.find(
          (f) => f.fileType === fileType
        );
        if (
          !format ||
          !['enabled', 'loading', 'active'].includes(
            healthState[row.packageId]?.state ?? ''
          ) ||
          slotRuntime.isOff(row.key)
        )
          continue;
        const granted =
          records.get(row.packageId)?.enabled.grantedCapabilities ?? [];
        return { row, format, canWrite: granted.includes('documents.write') };
      }
      return undefined;
    },
    composerSourcesFor: (role) => {
      if (!surfacesEnabled()) return [];
      return sortedRows('composerSource')
        .filter(
          (row) =>
            row.contribution.role === role &&
            ['enabled', 'loading', 'active'].includes(
              healthState[row.packageId]?.state ?? ''
            ) &&
            !slotRuntime.isOff(row.key)
        )
        .slice()
        .sort((a, b) => (a.key < b.key ? -1 : a.key > b.key ? 1 : 0));
    },
    queryComposerSource: async (key, request) => {
      if (!untrack(surfacesEnabled)) return { ok: false };
      const { packageId, contributionId } = splitKey(key);
      const result = await runHandler(
        key,
        `onComposerSource:${contributionId}`,
        (host) => [host, request]
      );
      // A throw or timeout is already charged to the contribution there.
      if (!result.ok) return { ok: false };
      const rows = parseComposerRows(result.value);
      if (rows) return { ok: true, rows };
      if (records.has(packageId)) {
        slotRuntime.reportSlotError(key, undefined, 'CONTRACT_VIOLATION');
      }
      return { ok: false };
    },
    sidebarGroupsFor: async (target, items) => {
      if (!untrack(surfacesEnabled)) return { groups: [], bulkActions: [] };
      return sidebarGroups.resolveFor(target, items);
    },
    slots: slotRuntime,
    appliedStyleSlots: () => styleSlots?.activeKeys() ?? [],
    translate: (key, messageKey) => {
      const { packageId } = splitKey(key);
      const namespace = manifestOf(packageId)?.locales.namespace ?? '';
      return services.translate(namespace, messageKey);
    },
    registerRuntimeEntry: async (entry) => {
      if (
        entry.manifest &&
        (entry.manifest.id !== entry.id ||
          entry.manifest.version !== entry.version)
      ) {
        throw new Error('Runtime entry id and version must match its manifest');
      }
      runtimeEntries.set(runtimeKey(entry.id, entry.version), entry);
      await enqueueApply(async () => {
        const current = untrack(services.enablement.effectiveSet);
        if (current.status !== 'ready') return;
        const pkg = current.set.packages.find(
          (p) => p.id === entry.id && p.version === entry.version
        );
        if (!pkg) return;
        const existing = records.get(entry.id);
        if (existing && existing.entry !== entry) {
          await disable(entry.id, 'updated');
        }
        if (
          !records.has(entry.id) &&
          health.peek(entry.id)?.state !== 'suspended'
        ) {
          enable(pkg, current.set.identity.profileId);
        }
      });
    },
    unregisterRuntimeEntry: async (id, version) => {
      if (version !== undefined) {
        runtimeEntries.delete(runtimeKey(id, version));
      } else {
        for (const [key, item] of [...runtimeEntries]) {
          if (item.id === id) runtimeEntries.delete(key);
        }
      }
      await enqueueApply(async () => {
        const record = records.get(id);
        if (!record) return;
        if (version !== undefined && record.enabled.version !== version) return;
        await disable(id, 'disabled');
      });
    },
    taskRun: (packageId, key) => taskRuns.get(packageId, key),
    watchTaskRun: (packageId, key, listener) =>
      taskRuns.watch(packageId, key, listener),
    cancelTaskRun: (packageId, key) => taskRuns.cancel(packageId, key),
    busListeners: () => bus.listenerCount(),
    dispose: async () => {
      await applying;
      await Promise.all(
        [...records.keys()].map((id) => disable(id, 'disabled'))
      );
    },
  };
}

function isProjection(value: unknown): value is SidebarGroupProjection {
  return (
    typeof value === 'object' &&
    value !== null &&
    Array.isArray((value as { groups?: unknown }).groups)
  );
}
