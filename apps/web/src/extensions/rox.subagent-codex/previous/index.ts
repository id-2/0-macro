// Web module of `rox.subagent-codex` (0.1.0 previous release for update/rollback testing).

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import { requestCancelDelegation } from '../model';
import { closeRefresh, openRefresh, publishRefresh } from '../refresh';
import { DelegationCard, SettingsPage } from '../views';
import manifest from './rox-extension.json';

let lastSessionId: string | undefined;

async function cancelDelegation(host: Host): Promise<void> {
  if (!lastSessionId) {
    host.ui.toast('ui_no_active_delegation');
    return;
  }
  const idx = await host.storage.get<string[]>(
    `session/${lastSessionId}/delegations`
  );
  const latest = idx?.value?.[idx.value.length - 1];
  if (!latest) {
    host.ui.toast('ui_no_active_delegation');
    return;
  }
  await requestCancelDelegation(host, latest);
  host.ui.toast('ui_cancel_requested');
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
    delegationCard: DelegationCard as Handler,
    cancelDelegation,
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
    return issues;
  },
});
