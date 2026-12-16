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
  sessionTurn,
  subscribeSessionTurns,
} from '@core/agent-session/session-turn';
import { toast } from '@core/component/Toast/Toast';
import { enableExtensionSurfacesV2 } from '@core/constant/featureFlags';
import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { fireAndForget } from '@core/util/fireAndForget';
import { getPlatform } from '@core/util/platform';
import type { NotificationSource } from '@notifications';
import {
  subscribeAgentSessionRenamed,
  subscribeAgentSessionUpdated,
} from '@queries/agent-session/session-metadata-sync';
import { EXTENSIONS_CSRF_HEADER } from '@queries/extensions/client';
import { useExtensionEffectiveSetQuery } from '@queries/extensions/effective-set';
import { Telemetry } from '@rox-one/observability';
import { onCleanup, type ParentProps } from 'solid-js';
import type {
  EffectiveSetState,
  ExtensionEnablementSource,
  NotificationFeed,
  PackageTranslator,
  SessionUpdateFeed,
} from './context/contracts';
import { ExtensionHostContextProvider } from './context/extension-host-context';
import type { ObjectRef } from './core/types';
import { EXTENSION_ENTRIES } from './entries.generated';
import { HOTKEY_COMMAND_SINK } from './hotkey-command-sink';
import { EXTENSION_MANIFESTS } from './manifests.generated';
import type {
  BrokerRequest,
  BrokerResponse,
  BrokerTransport,
  PackagePolicy,
} from './primitives/broker';
import { createExtensionHost, type ExtensionHost } from './primitives/host';
import { HostCallError } from './primitives/host-call-error';
import { AdditiveSlot } from './views/extension-slot';

/** The management API's effective set as the host's enablement source. Never suspends the app. */
function useEnablementSource(): ExtensionEnablementSource {
  const query = useExtensionEffectiveSetQuery();
  return {
    effectiveSet: (): EffectiveSetState => {
      if (query.isSuccess) return { status: 'ready', set: query.data };
      if (query.isError) return { status: 'error' };
      return { status: 'pending' };
    },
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
    if (errorResponse) return errorResponse;
    throw new HostCallError('host_unavailable');
  },
};

function splitContentForRef(ref: ObjectRef): SplitContent | undefined {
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

function openObjectBeside(target: ObjectRef, beside: ObjectRef): void {
  const manager = globalSplitManager();
  const content = splitContentForRef(target);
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
  const host = createExtensionHost({
    enablement: useEnablementSource(),
    entries: EXTENSION_ENTRIES,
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
    openBeside: openObjectBeside,
    protectedSurface: isProtectedSurface,
    toast: (text) => {
      toast.alert(text);
    },
    reportError: (error, tags) => Telemetry.error(error, tags),
    surfacesEnabled: () => surfacesFlag().enabled,
    styleSurface: document.documentElement.style,
  });
  onCleanup(() => fireAndForget(host.dispose(), 'extension-host'));
  return (
    <ExtensionHostContextProvider host={host}>
      {props.children}
      <div
        class="pointer-events-none fixed inset-0 z-modal-overlay *:pointer-events-auto"
        data-extension-overlay
      >
        <AdditiveSlot slot="app-overlay" props={{}} />
      </div>
    </ExtensionHostContextProvider>
  );
}
