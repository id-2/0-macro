// Web module of `rox.session-search` (v0.1.1, D02).
// Server agent tools run in `crates/extension_packages/src/session_search`.
// Adapted from @deepseek-ai/dsh-experimental-session-search (MIT, rev da0d9842).

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import { deleteExtensionData } from './model';
import { closeRefresh, openRefresh, publishRefresh } from './refresh';
import manifest from './rox-extension.json';
import { ResultsPanel, SettingsPage } from './views';

async function openSearch(host: Host): Promise<void> {
  await host.ui.open('results');
}

function onSessionUpdated(
  _host: Host,
  event: HostEvent<{ sessionId?: string }>
): void {
  if (typeof event.payload.sessionId === 'string') {
    publishRefresh(event.payload.sessionId);
  }
}

export async function diagnose(
  host: Host
): Promise<{ code: string; messageKey: string }[]> {
  const problems: { code: string; messageKey: string }[] = [];
  if (!host.permissions.has('sessions.read')) {
    problems.push({
      code: 'permission_revoked',
      messageKey: 'error_permission_denied',
    });
  }
  const maxResults = host.settings.get<number>('max-search-results');
  const timeoutMs = host.settings.get<number>('search-timeout-ms');
  const contextLines = host.settings.get<number>('highlight-context-lines');
  if (
    typeof maxResults !== 'number' ||
    maxResults < 1 ||
    maxResults > 100 ||
    typeof timeoutMs !== 'number' ||
    timeoutMs < 1000 ||
    timeoutMs > 30000 ||
    typeof contextLines !== 'number' ||
    contextLines < 1 ||
    contextLines > 10
  ) {
    problems.push({
      code: 'invalid_input',
      messageKey: 'error_invalid_settings',
    });
  }
  return problems;
}

export { deleteExtensionData };

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    resultsPanel: ResultsPanel as Handler,
    openSearch,
    settingsPage: SettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate() {
    openRefresh();
  },
  deactivate() {
    closeRefresh();
  },
  diagnose,
});
