/**
 * App-facing production composition of the extension host. Mounted once by
 * `AppProviders`. Imports no package code: the generated table holds only
 * `import()` loaders, the manifest table only data.
 */
import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { interfaceLanguage, t } from '@app/lib/i18n';
import { paneRoute } from '@app/routes/app-route';
import { globalSplitManager } from '@app/signal/splitLayout';
import type { SplitContent } from '@components/app/split-layout/layoutManager';
import {
  isWorkingTurn,
  sessionTurn,
  subscribeSessionTurns,
} from '@core/agent-session/session-turn';
import { toast } from '@core/component/Toast/Toast';
import { enableExtensionSurfacesV2 } from '@core/constant/featureFlags';
import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { fireAndForget } from '@core/util/fireAndForget';
import { getPlatform } from '@core/util/platform';
import { uploadFile } from '@core/util/upload';
import type { NotificationSource } from '@notifications';
import {
  subscribeAgentSessionRenamed,
  subscribeAgentSessionUpdated,
} from '@queries/agent-session/session-metadata-sync';
import {
  EXTENSIONS_CSRF_HEADER,
  extensionsClient,
} from '@queries/extensions/client';
import {
  safeModeOf,
  useExtensionEffectiveSetQuery,
} from '@queries/extensions/effective-set';
import { invalidateExtensionState } from '@queries/extensions/queries';
import { Telemetry } from '@rox-one/observability';
import { storageServiceClient } from '@service-storage/client';
import {
  type Accessor,
  createEffect,
  createSignal,
  onCleanup,
  type ParentProps,
} from 'solid-js';
import type {
  EffectiveSetState,
  ExtensionEnablementSource,
  NotificationFeed,
  PackageTranslator,
  SessionUpdateFeed,
} from './context/contracts';
import { ExtensionHostContextProvider } from './context/extension-host-context';
import type { ObjectRef, ObjectType } from './core/types';
import { EXTENSION_ENTRIES } from './entries.generated';
import { HOTKEY_COMMAND_SINK } from './hotkey-command-sink';
import { EXTENSION_MANIFESTS } from './manifests.generated';
import type {
  BrokerRequest,
  BrokerResponse,
  BrokerTransport,
  PackagePolicy,
} from './primitives/broker';
import { createExtensionHmrController } from './primitives/hmr';
import { createExtensionHost, type ExtensionHost } from './primitives/host';
import { HostCallError } from './primitives/host-call-error';
import {
  type BootReport,
  dropMarks,
  forgetCutLoads,
  readBoot,
  tabSafeMode,
  withLoadMarks,
} from './primitives/load-marks';
import { bindBuiltInWorkerEntry } from './sandbox/built-in-worker';
import { followTestBundle, TEST_BUNDLE_ID } from './sandbox/test-bundle';
import { initExtensionUiKit } from './ui-kit-bridge';
import { AdditiveSlot } from './views/extension-slot';
import { SafeModeBanner } from './views/safe-mode-banner';

const APP_ENTRIES = EXTENSION_ENTRIES.map(bindBuiltInWorkerEntry);
const DEVICE_ID_KEY = 'rox.extensions.device-id';

/** A random id of this browser profile, so a safe mode record names the device that reported it. */
function deviceId(): string | undefined {
  try {
    const held = localStorage.getItem(DEVICE_ID_KEY);
    if (held) return held;
    const fresh = crypto.randomUUID();
    localStorage.setItem(DEVICE_ID_KEY, fresh);
    return fresh;
  } catch {
    return undefined;
  }
}

/**
 * The management API's effective set as the host's enablement source. Never
 * suspends the app.
 *
 * Safe mode: after 3 starts in a row cut while a package chunk loaded, the
 * source stays `pending` (no chunk loads) until the server holds a
 * `crash_loop` record, then follows the empty set the server returns. With
 * `?safe=1` the tab applies an empty set and writes nothing to the server.
 */
function useEnablementSource(options: {
  boot: BootReport;
  tabSafe: Accessor<boolean>;
  fallBackToTab: () => void;
}) {
  const query = useExtensionEffectiveSetQuery();
  const workingSessions = new Set<string>();
  onCleanup(
    subscribeSessionTurns((sessionId) => {
      const turn = sessionTurn(sessionId);
      if (isWorkingTurn(turn)) {
        workingSessions.add(sessionId);
      } else if (workingSessions.delete(sessionId)) {
        fireAndForget(
          invalidateExtensionState({ broadcast: false }),
          'extension-host'
        );
      }
    })
  );
  const [entering, setEntering] = createSignal(
    options.boot.crashLoop && !options.tabSafe()
  );
  if (entering()) {
    const enterCrashLoopSafeMode = async () => {
      const result = await extensionsClient.enterSafeMode({
        reason: 'crash_loop',
        deviceId: deviceId(),
        suspects: options.boot.suspects,
      });
      // Without a server record the tab still keeps packages off.
      if (result.isOk()) forgetCutLoads(localStorage);
      else options.fallBackToTab();
      await query.refetch();
      setEntering(false);
    };
    fireAndForget(enterCrashLoopSafeMode(), 'extension-host');
  }
  const source: ExtensionEnablementSource = {
    effectiveSet: (): EffectiveSetState => {
      if (entering()) return { status: 'pending' };
      if (query.isSuccess) {
        if (options.tabSafe()) {
          return {
            status: 'ready',
            set: { ...query.data, packages: [], slotHolders: {} },
          };
        }
        return { status: 'ready', set: query.data };
      }
      if (query.isError) return { status: 'error' };
      return { status: 'pending' };
    },
  };
  return {
    source,
    record: () => (query.isSuccess ? safeModeOf(query.data) : undefined),
    refetch: () => query.refetch(),
  };
}

/** Package messages live under `<namespace>.<key>` of the app catalog (contract 4.1). */
const translatePackage: PackageTranslator = (namespace, key, params) =>
  // The key set is per package and generated; the app's typed key union does
  // not include it.
  t(`${namespace}.${key}` as Parameters<typeof t>[0], params);

function notificationFeed(source: NotificationSource): NotificationFeed {
  return {
    subscribe: (listener) =>
      source.subscribe((notification) =>
        listener({ id: notification.id, entityId: notification.entity_id })
      ),
  };
}

/** In-tab `session.updated` feed backed by live fold turns and session metadata updates. */
function createSessionUpdateFeed(): SessionUpdateFeed {
  return {
    subscribe: (listener) => {
      const offTurns = subscribeSessionTurns((sessionId) => {
        listener({ sessionId, status: sessionTurn(sessionId) ?? 'idle' });
      });
      const offMetadata = subscribeAgentSessionUpdated((event) => {
        listener({
          sessionId: event.agentSessionId,
          status: sessionTurn(event.agentSessionId) ?? 'idle',
        });
      });
      const offRenamed = subscribeAgentSessionRenamed((event) => {
        listener({
          sessionId: event.agentSessionId,
          status: sessionTurn(event.agentSessionId) ?? 'idle',
        });
      });
      return () => {
        offTurns();
        offMetadata();
        offRenamed();
      };
    },
  };
}

function brokerUrl(request: BrokerRequest): string {
  if (request.service === 'agent-harness') {
    return `${SERVER_HOSTS['agent-harness']}${request.path}`;
  }
  return `${SERVER_HOSTS['document-storage-service']}/extensions${request.path}`;
}

/** Production broker transport over bearer-authenticated `fetchWithToken`. */
/** Views save settings without waiting, so the host says why one was refused. */
function isTeamSettingRefusal(
  request: BrokerRequest,
  response: BrokerResponse
): boolean {
  return (
    request.service === 'extensions' &&
    request.method === 'PUT' &&
    /\/packages\/[^/]+\/settings\//.test(request.path) &&
    response.status === 403
  );
}

const productionBrokerTransport: BrokerTransport = {
  async send(request: BrokerRequest): Promise<BrokerResponse> {
    let errorResponse: BrokerResponse | undefined;
    const headers: Record<string, string> = {
      'Content-Type': 'application/json',
    };
    if (request.service === 'extensions' && request.method !== 'GET') {
      headers[EXTENSIONS_CSRF_HEADER] = '1';
    }
    const result = await fetchWithToken<object, string>(brokerUrl(request), {
      method: request.method,
      headers,
      body:
        request.body !== undefined ? JSON.stringify(request.body) : undefined,
      signal: request.signal,
      retry: { maxTries: 1 },
      errorResponseHandler: async (response) => {
        const body: unknown = await response.json().catch(() => undefined);
        errorResponse = { status: response.status, body };
        return {
          code: String(response.status),
          message: String(response.status),
        };
      },
    });
    if (result.isOk()) return { status: 200, body: result.value ?? {} };
    if (errorResponse) {
      if (isTeamSettingRefusal(request, errorResponse))
        toast.failure(t('extensionHost.settingsAdminOnly'));
      return errorResponse;
    }
    throw new HostCallError('host_unavailable');
  },
};

async function documentFileType(
  documentId: string
): Promise<string | undefined> {
  const result = await storageServiceClient.getDocumentMetadata({
    documentId,
  });
  return result.isOk()
    ? (result.value.documentMetadata.fileType ?? undefined)
    : undefined;
}

/**
 * The split a ref opens. A `document` or `file` ref whose file type a live
 * `documentProvider` declares (`provides`) opens the document host, where
 * that provider shows it; every other ref opens its built-in block.
 * `provides` is undefined while no provider is registered, so no file type
 * is looked up.
 */
export async function splitContentForRef(
  ref: ObjectRef,
  provides: ((fileType: string) => boolean) | undefined,
  fileTypeOf: (
    documentId: string
  ) => Promise<string | undefined> = documentFileType
): Promise<SplitContent | undefined> {
  if (provides && (ref.type === 'document' || ref.type === 'file')) {
    const fileType = await fileTypeOf(ref.id);
    if (fileType && provides(fileType)) return { type: 'unknown', id: ref.id };
  }
  return builtinContentForRef(ref);
}

function builtinContentForRef(ref: ObjectRef): SplitContent | undefined {
  switch (ref.type) {
    case 'agent-session':
      return { type: 'agent', id: ref.id };
    case 'task':
      return { type: 'task', id: ref.id };
    case 'document':
      return { type: 'md', id: ref.id };
    case 'project':
      return { type: 'project', id: ref.id };
    case 'channel':
      return { type: 'channel', id: ref.id };
    case 'email-thread':
      return { type: 'email', id: ref.id };
    case 'file':
      return { type: 'unknown', id: ref.id };
    default:
      return undefined;
  }
}

function objectRefForSplitContent(
  content: SplitContent | undefined
): { type: ObjectType; id: string } | undefined {
  if (!content || !content.id) return undefined;
  switch (content.type) {
    case 'agent':
      return { type: 'agent-session', id: content.id };
    case 'task':
      return { type: 'task', id: content.id };
    case 'md':
      return { type: 'document', id: content.id };
    case 'project':
      return { type: 'project', id: content.id };
    case 'channel':
      return { type: 'channel', id: content.id };
    case 'email':
      return { type: 'email-thread', id: content.id };
    default:
      return undefined;
  }
}

export function openExtensionPanel(
  packageId: string,
  contributionId: string
): void {
  const manager = globalSplitManager();
  if (!manager) return;
  manager.openWithSplit(
    {
      type: 'component',
      id: 'extension-view',
      params: { extension: packageId, view: contributionId },
      entryMetadata: {
        route: paneRoute({
          id: 'view-extension',
          params: { extensionId: packageId, viewId: contributionId },
        }),
      },
    },
    { activate: true, search: {} }
  );
}

/**
 * Runs a package's first-run action: honors `listing.firstRun.panel` (including
 * `side-panel` views) or `listing.firstRun.command` first, then falls back to
 * the first non-side-panel panel, any panel, or the first command. Returns `false`
 * when the package has neither (so callers fall back to the installed package card).
 */
export function launchPackageFirstRun(
  host: ExtensionHost | undefined,
  packageId: string,
  options?: { onOpenPanel?: () => void }
): boolean {
  if (!host) return false;
  const manifest = EXTENSION_MANIFESTS.find((m) => m.id === packageId);
  const allPanels = host.registries
    .rows('panel')
    .filter((row) => row.packageId === packageId);
  const allCommands = host.registries
    .rows('command')
    .filter((row) => row.packageId === packageId);

  const openPanel = (contributionId: string): true => {
    openExtensionPanel(packageId, contributionId);
    options?.onOpenPanel?.();
    return true;
  };
  const runCmd = (contributionId: string): true => {
    fireAndForget(
      host.runCommand(`${packageId}/${contributionId}`),
      'extension-host'
    );
    return true;
  };

  const preferredPanelId = manifest?.listing?.firstRun?.panel;
  if (preferredPanelId) {
    const match = allPanels.find(
      (row) => row.contribution.id === preferredPanelId
    );
    if (match) return openPanel(match.contribution.id);
  }

  const preferredCommandId = manifest?.listing?.firstRun?.command;
  if (preferredCommandId) {
    const match = allCommands.find(
      (row) => row.contribution.id === preferredCommandId
    );
    if (match) return runCmd(match.contribution.id);
  }

  const fallbackPanel =
    allPanels.find((row) => row.contribution.placement !== 'side-panel') ??
    allPanels[0];
  if (fallbackPanel) return openPanel(fallbackPanel.contribution.id);

  const fallbackCommand = allCommands[0];
  if (fallbackCommand) return runCmd(fallbackCommand.contribution.id);

  return false;
}

/**
 * `Host.documents.create`: the app's upload path with a `name.fileType` file,
 * which keeps a file type only a provider knows (documents service).
 */
async function createProviderDocument(request: {
  name: string;
  fileType: string;
  bytes: Uint8Array;
}): Promise<ObjectRef<'document'>> {
  const file = new File(
    [request.bytes as Uint8Array<ArrayBuffer>],
    `${request.name}.${request.fileType}`
  );
  const result = await uploadFile(file, 'dss', {
    hideProgressIndicator: true,
  });
  if (result.failed || result.type !== 'document') {
    throw new HostCallError('host_unavailable');
  }
  return { type: 'document', id: result.documentId, title: result.name };
}

async function openObjectBeside(
  host: ExtensionHost,
  target: ObjectRef,
  beside: ObjectRef,
  signal: AbortSignal
): Promise<void> {
  const content = await splitContentForRef(
    target,
    host.registries.rows('documentProvider').length > 0
      ? (fileType) => host.documentProviderFor(fileType) !== undefined
      : undefined
  );
  // The package may have been turned off while the file type loaded.
  if (signal.aborted) throw new HostCallError('deactivated');
  const manager = globalSplitManager();
  if (!manager || !content) throw new HostCallError('host_unavailable');
  const besideSplit = manager
    .splits()
    .find((split) => split.content.id === beside.id);
  const handle = besideSplit ? manager.getSplit(besideSplit.id) : undefined;
  const result = manager.openWithSplit(content, {
    activate: true,
    preferNewSplit: true,
    ...(handle ? { handle } : {}),
  });
  if (result.status === 'unavailable')
    throw new HostCallError('host_unavailable');
}

function isProtectedSurface(): boolean {
  const manager = globalSplitManager();
  if (!manager) return false;
  const activeId = manager.activeSplitId();
  const active = manager.splits().find((split) => split.id === activeId);
  return (
    active?.content.type === 'component' && active.content.id === 'passwords'
  );
}

export function ExtensionHostProvider(
  props: ParentProps<{
    notificationSource: NotificationSource;
    /** Bound at host construction. Read the current policy inside this resolver. */
    packagePolicy?: PackagePolicy;
  }>
) {
  const surfacesFlag = useFeatureFlag(enableExtensionSurfacesV2);
  // Register native @ui and composite views for @rox-one/extension-sdk/ui before any extension mounts.
  initExtensionUiKit();
  // Read before any chunk loads: marks that survived the last start are cut loads.
  const boot = readBoot(localStorage);
  const [tabSafe, setTabSafe] = createSignal(
    tabSafeMode(window.location.search)
  );
  const enablement = useEnablementSource({
    boot,
    tabSafe,
    fallBackToTab: () => setTabSafe(true),
  });
  // Closing the tab or reloading for a new app version is not a cut load.
  const drop = () => dropMarks(localStorage);
  window.addEventListener('pagehide', drop);
  window.addEventListener('vite:preloadError', drop);
  onCleanup(() => {
    window.removeEventListener('pagehide', drop);
    window.removeEventListener('vite:preloadError', drop);
  });
  const host = createExtensionHost({
    enablement: enablement.source,
    entries: withLoadMarks(APP_ENTRIES, localStorage),
    manifests: EXTENSION_MANIFESTS,
    platform: getPlatform(),
    commands: HOTKEY_COMMAND_SINK,
    translate: translatePackage,
    locale: () => interfaceLanguage(),
    notifications: notificationFeed(props.notificationSource),
    sessionUpdates: createSessionUpdateFeed(),
    transport: productionBrokerTransport,
    packagePolicy: props.packagePolicy,
    openPanel: openExtensionPanel,
    openBeside: (target, beside, signal) =>
      openObjectBeside(host, target, beside, signal),
    createDocument: createProviderDocument,
    protectedSurface: isProtectedSurface,
    toast: (text) => {
      toast.alert(text);
    },
    reportError: (error, tags) => Telemetry.error(error, tags),
    surfacesEnabled: () => surfacesFlag().enabled,
    styleSurface: document.documentElement.style,
  });
  onCleanup(() => fireAndForget(host.dispose(), 'extension-host'));
  followTestBundle({
    host,
    effectiveSet: enablement.source.effectiveSet,
    read: async (version, signal) => {
      const result = await extensionsClient.testBundle(
        TEST_BUNDLE_ID,
        version,
        signal
      );
      if (result.isErr()) throw new Error(result.error.code);
      return result.value;
    },
    reportError: (error) =>
      Telemetry.error(error, {
        surface: 'extension',
        extensionId: TEST_BUNDLE_ID,
        code: 'CHUNK_LOAD_FAILED',
      }),
  });
  const hmr = createExtensionHmrController(host);
  onCleanup(() => hmr.dispose());
  let lastOpenedKey: string | undefined;
  createEffect(() => {
    const manager = globalSplitManager();
    if (!manager) return;
    const activeId =
      typeof manager.activeSplitId === 'function'
        ? manager.activeSplitId()
        : undefined;
    const activeContent = activeId
      ? manager.splits().find((split) => split.id === activeId)?.content
      : undefined;
    const ref = objectRefForSplitContent(activeContent);
    if (!ref) {
      lastOpenedKey = undefined;
      return;
    }
    const key = `${ref.type}:${ref.id}`;
    if (key === lastOpenedKey) return;
    lastOpenedKey = key;
    host.emit('object.opened', { type: ref.type, id: ref.id });
  });
  return (
    <ExtensionHostContextProvider host={host}>
      {props.children}
      <div
        class="pointer-events-none fixed inset-0 z-modal-overlay *:pointer-events-auto"
        data-extension-overlay
      >
        <AdditiveSlot slot="app-overlay" props={{}} />
      </div>
      <SafeModeBanner
        record={enablement.record()}
        tabOnly={tabSafe()}
        onExitTab={() => setTabSafe(false)}
        onDisableSuspectAndExit={async (packageId) => {
          const profilesResult = await extensionsClient.profiles();
          if (profilesResult.isErr()) {
            throw new Error(profilesResult.error.code);
          }
          const profile =
            profilesResult.value.find((p) => p.kind === 'personal') ??
            profilesResult.value[0];
          if (!profile) throw new Error('not_found');
          const planResult = await extensionsClient.plan(profile.profileId, [
            { kind: 'disable', packageId },
          ]);
          if (planResult.isErr()) throw new Error(planResult.error.code);
          const { planId, digest } = planResult.value;
          const consentResult = await extensionsClient.consent(
            profile.profileId,
            planId,
            digest
          );
          if (consentResult.isErr()) throw new Error(consentResult.error.code);
          const applyResult = await extensionsClient.apply(
            'disable',
            profile.profileId,
            packageId,
            { planId, digest }
          );
          if (applyResult.isErr()) throw new Error(applyResult.error.code);
          const exitResult = await extensionsClient.exitSafeMode();
          if (exitResult.isErr()) throw new Error(exitResult.error.code);
          await enablement.refetch();
        }}
        onExit={async () => {
          const result = await extensionsClient.exitSafeMode();
          if (result.isErr()) throw new Error(result.error.code);
          await enablement.refetch();
        }}
      />
    </ExtensionHostContextProvider>
  );
}
