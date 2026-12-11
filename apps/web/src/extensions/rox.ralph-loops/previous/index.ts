// Web module of `rox.ralph-loops` (0.1.0 previous release).

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import { requestStopRun } from '../model';
import { closeRefresh, openRefresh, publishRefresh } from '../refresh';
import { RalphCard, SettingsPage } from '../views';
import manifest from './rox-extension.json';

let lastSessionId: string | undefined;

async function stopRalphRun(host: Host): Promise<void> {
  if (!lastSessionId) {
    host.ui.toast('ui_no_active_run');
    return;
  }
  const idx = await host.storage.get<string[]>(`session/${lastSessionId}/runs`);
  const latest = idx?.value?.[idx.value.length - 1];
  if (!latest) {
    host.ui.toast('ui_no_active_run');
    return;
  }
  await requestStopRun(host, latest);
  host.ui.toast('ui_stop_requested');
}

async function onSessionUpdated(
  _host: Host,
  event: HostEvent<{ sessionId?: string }>
): Promise<void> {
  const sessionId = event.payload.sessionId;
  if (!sessionId) return;
  lastSessionId = sessionId;
  publishRefresh(sessionId);
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    ralphCard: RalphCard as Handler,
    stopRalphRun,
    settingsPage: SettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate() {
    openRefresh();
  },
  deactivate() {
    closeRefresh();
    lastSessionId = undefined;
  },
  async diagnose(host: Host) {
    const issues: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('sessions.start')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_sessions_start_missing',
      });
    }
    return issues;
  },
});
