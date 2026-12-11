// Previous release (v0.1.0) web module of `rox.session-search` for rollback testing.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import { closeRefresh, openRefresh, publishRefresh } from '../refresh';
import { ResultsPanel, SettingsPage } from '../views';
import manifest from './rox-extension.json';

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
  async diagnose(host: Host) {
    return host.permissions.has('sessions.read')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_permission_denied' }];
  },
});
