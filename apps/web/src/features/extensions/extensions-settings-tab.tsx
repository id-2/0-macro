import { useOpenAgentDm } from '@app/features/agent-dms/open-agent-dm';
import { useOpenBotProfile } from '@app/features/bot-profile/open-bot-profile';
import { useOptionalExtensionHost } from '@app/lib/extension-host/context/extension-host-context';
import { launchPackageFirstRun } from '@app/lib/extension-host/extension-host';
import { interfaceLanguage, t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { useSettingsState } from '@core/constant/SettingsState';
import { fireAndForget } from '@core/util/fireAndForget';
import { getPlatform } from '@core/util/platform';
import {
  documentStorageTransport,
  extensionsClient,
} from '@queries/extensions/client';
import { type as osType } from '@tauri-apps/plugin-os';
import { createSignal, Suspense } from 'solid-js';
import { ExtensionsProvider } from './context/extensions-context';
import type { ExtensionsSearch, ExtensionsTab } from './core/route';
import type { ExtensionPlatform } from './core/types';
import { ExtensionsRoot } from './extensions-root';
import { createBotsSource } from './queries/bots';
import { createExtensionsSource } from './queries/source';

function devicePlatform(): ExtensionPlatform {
  const platform = getPlatform();
  if (platform !== 'desktop') return platform;
  const os = osType();
  if (os === 'macos' || os === 'windows' || os === 'linux') return os;
  return 'linux';
}

/**
 * Settings tab entry (`/settings/extensions`): renders the Extensions surface
 * inside Settings with local tab/search state, matching `ExtensionsRouteView`.
 */
export function ExtensionsSettingsTab() {
  const [tab, setTab] = createSignal<ExtensionsTab>('browse');
  const [packageId, setPackageId] = createSignal<string | undefined>(undefined);
  const [search, setSearch] = createSignal<ExtensionsSearch>({});
  const { selectTab, closeSettings } = useSettingsState();
  const extensionHost = useOptionalExtensionHost();
  const openBot = useOpenBotProfile();
  const agentDm = useOpenAgentDm(openBot, () => [tab(), packageId()]);

  const capabilities = {
    source: createExtensionsSource(extensionsClient),
    bots: createBotsSource(extensionsClient, documentStorageTransport),
    language: interfaceLanguage,
    device: devicePlatform(),
    newOperationId: () => crypto.randomUUID(),
  };

  return (
    <Suspense
      fallback={
        <p role="status" class="p-4 text-sm text-ink-muted">
          {t('extensions.loading')}
        </p>
      }
    >
      <ExtensionsProvider value={capabilities}>
        <ExtensionsRoot
          location={{ tab, packageId, search }}
          host={{
            go: (nextTab, nextPackage) => {
              setTab(nextTab);
              setPackageId(nextPackage);
            },
            setSearch: (patch) =>
              setSearch((current) => ({ ...current, ...patch })),
            openFirstRun: (id) => {
              if (extensionHost?.health(id)?.state === 'suspended') {
                extensionHost.resume(id);
              }
              if (
                launchPackageFirstRun(extensionHost, id, {
                  onOpenPanel: () => closeSettings?.(),
                })
              ) {
                return;
              }
              setTab('installed');
              setPackageId(id);
            },
            openConnections: () => selectTab('Connected'),
            announceBot: (name, handle) =>
              toast.success(
                handle
                  ? t('extensions.bots_ready', { name, handle })
                  : t('extensions.bots_readyUntagged', { name })
              ),
            openBot,
            openBotChat: (botId) =>
              fireAndForget(agentDm.open(botId), 'extensions'),
            restart: () => window.location.reload(),
            isSuspended: (id) =>
              extensionHost?.health(id)?.state === 'suspended',
            resume: (id) => extensionHost?.resume(id),
          }}
        />
      </ExtensionsProvider>
    </Suspense>
  );
}
