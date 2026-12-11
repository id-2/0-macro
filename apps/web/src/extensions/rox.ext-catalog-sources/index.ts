// Web module of `rox.ext-catalog-sources` (D16, release 0.1.1).
// Adapted from @deepseek-ai/dsh-experimental-plugin-market-bundle (MIT); notice in extensions/rox.ext-catalog-sources/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@macro-inc/extension-sdk';
import { type CatalogSourceConfig, isValidHttpsSourceUrl } from './model';
import manifest from './rox-extension.json';
import { CuratorDraftsPanel, SourcesSettingsPage } from './views';

const listeners = new Set<() => void>();

async function importIndex(host: Host): Promise<void> {
  if (!host.permissions.has('network.connect')) {
    host.ui.toast('diag_no_network');
    return;
  }
  await host.storage.set('sources/last-import-request', {
    requestedAt: Date.now(),
  });
  host.ui.toast('ui_import_requested');
}

export function activeListenerCount(): number {
  return listeners.size;
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    sourcesSettingsPage: SourcesSettingsPage,
    curatorDraftsPanel: CuratorDraftsPanel,
    importIndex,
  },
  activate(host: Host) {
    const dispose = host.permissions.onChange(() => {
      host.log.info('catalog_sources_permissions_updated');
    });
    listeners.add(dispose);
  },
  deactivate() {
    for (const dispose of listeners) dispose();
    listeners.clear();
  },
  async diagnose(host: Host) {
    const issues: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('network.connect')) {
      issues.push({
        code: 'missing_network_permission',
        messageKey: 'diag_no_network',
      });
    }
    const sources =
      (host.settings.get('sources') as unknown as CatalogSourceConfig[]) ?? [];
    if (sources.some((s) => !isValidHttpsSourceUrl(s.url))) {
      issues.push({
        code: 'invalid_source_url',
        messageKey: 'diag_invalid_source_url',
      });
    }
    return issues;
  },
});
