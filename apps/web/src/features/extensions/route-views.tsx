import { useOpenBotProfile } from '@app/features/bot-profile/open-bot-profile';
import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { useOptionalExtensionHost } from '@app/lib/extension-host/context/extension-host-context';
import { launchPackageFirstRun } from '@app/lib/extension-host/extension-host';
import { interfaceLanguage, t } from '@app/lib/i18n';
import {
  createSearchParams,
  useNavigate,
  useParams,
} from '@app/lib/split-router';
import { useSplitPanelOrThrow } from '@components/app/split-layout/layoutUtils';
import {
  usePageViewTracking,
  withAuth,
} from '@components/app/split-layout/split-router/app-route-shell';
import { SplitPanel } from '@components/app/split-panel';
import { toast } from '@core/component/Toast/Toast';
import { enableExtensionSurfacesV2 } from '@core/constant/featureFlags';
import { fireAndForget } from '@core/util/fireAndForget';
import { getPlatform } from '@core/util/platform';
import {
  documentStorageTransport,
  extensionsClient,
} from '@queries/extensions/client';
import { type as osType } from '@tauri-apps/plugin-os';
import { onMount, Suspense } from 'solid-js';
import { ExtensionsProvider } from './context/extensions-context';
import {
  EXTENSIONS_TABS,
  type ExtensionsTab,
  extensionsPath,
  extensionsSearch,
} from './core/route';
import type { ExtensionPlatform } from './core/types';
import { ExtensionsRoot } from './extensions-root';
import { createBotsSource } from './queries/bots';
import { createExtensionsSource } from './queries/source';

/** The device's platform in the manifest's vocabulary. */
function devicePlatform(): ExtensionPlatform {
  const platform = getPlatform();
  if (platform !== 'desktop') return platform;
  const os = osType();
  if (os === 'macos' || os === 'windows' || os === 'linux') return os;
  return 'linux';
}

function parseTab(
  value: string | undefined,
  guideEnabled: boolean
): ExtensionsTab {
  if (value === 'guide' && !guideEnabled) return 'browse';
  return EXTENSIONS_TABS.find((tab) => tab === value) ?? 'browse';
}

/**
 * `/extensions/:tab?/:packageId?`: production composition. Closed to agents
 * in v0.1 (the route has no `OPEN_TO_AGENTS`). Visible to every signed-in
 * person; organization policy is the service's answer per package.
 */
export const ExtensionsRouteView = withAuth(() => {
  usePageViewTracking('extensions');
  const panel = useSplitPanelOrThrow();
  onMount(() => panel.handle.setDisplayName(t('extensions.title')));
  const params = useParams<{ tab?: string; packageId?: string }>();
  const [search, setSearch] = createSearchParams(extensionsSearch);
  const navigate = useNavigate();
  const extensionHost = useOptionalExtensionHost();
  const openBot = useOpenBotProfile();
  const surfacesFlag = useFeatureFlag(enableExtensionSurfacesV2);

  const capabilities = {
    source: createExtensionsSource(extensionsClient),
    bots: createBotsSource(extensionsClient, documentStorageTransport),
    language: interfaceLanguage,
    device: devicePlatform(),
    newOperationId: () => crypto.randomUUID(),
  };

  // Moving between tabs and cards keeps the profile and query in the URL.
  const go = (tab: ExtensionsTab, packageId?: string) => {
    fireAndForget(
      Promise.resolve(
        navigate(extensionsPath(tab, packageId), {
          search: { [extensionsSearch.namespace]: (current) => current },
        })
      ),
      'extensions'
    );
  };

  return (
    <SplitPanel.Root>
      <SplitPanel.Body>
        <Suspense
          fallback={
            <p role="status" class="p-4 text-sm text-ink-muted">
              {t('extensions.loading')}
            </p>
          }
        >
          <ExtensionsProvider value={capabilities}>
            <ExtensionsRoot
              location={{
                tab: () => parseTab(params.tab, surfacesFlag().enabled),
                packageId: () => params.packageId || undefined,
                search: () => search,
              }}
              host={{
                go,
                setSearch: (patch) => setSearch(patch),
                openFirstRun: (packageId) => {
                  if (extensionHost?.health(packageId)?.state === 'suspended') {
                    extensionHost.resume(packageId);
                  }
                  if (!launchPackageFirstRun(extensionHost, packageId)) {
                    go('installed', packageId);
                  }
                },
                openConnections: () => navigate('/settings/connections'),
                announceBot: (name, handle) =>
                  toast.success(
                    handle
                      ? t('extensions.bots_ready', { name, handle })
                      : t('extensions.bots_readyUntagged', { name })
                  ),
                openBot,
                restart: () => window.location.reload(),
                isSuspended: (packageId) =>
                  extensionHost?.health(packageId)?.state === 'suspended',
                resume: (packageId) => extensionHost?.resume(packageId),
              }}
            />
          </ExtensionsProvider>
        </Suspense>
      </SplitPanel.Body>
    </SplitPanel.Root>
  );
});
