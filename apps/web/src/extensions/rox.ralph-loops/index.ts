// Web module of `rox.ralph-loops` (0.1.1).
// Adapted from @deepseek-ai/dsh-experimental-ralph-bundle (MIT); notices in
// extensions/rox.ralph-loops/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import { isValidMaxRounds, requestStopRun } from './model';
import { closeRefresh, openRefresh, publishRefresh } from './refresh';
import manifest from './rox-extension.json';
import { RalphCard, SettingsPage } from './views';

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
    if (!host.permissions.has('sessions.read')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_sessions_read_missing',
      });
    }
    if (!host.permissions.has('sessions.start')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_sessions_start_missing',
      });
    }
    if (!host.permissions.has('sessions.write')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_sessions_write_missing',
      });
    }
    const maxRounds = Number(host.settings.get<number>('max-rounds') ?? 64);
    if (!isValidMaxRounds(maxRounds)) {
      issues.push({
        code: 'invalid_setting',
        messageKey: 'diag_max_rounds_invalid',
      });
    }
    return issues;
  },
});
