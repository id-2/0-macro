// Web module of `rox.subagent-claude-code` (0.1.1).
// Adapted from @deepseek-ai/dsh-subagent-claude-code (MIT); notices in
// extensions/rox.subagent-claude-code/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@rox-one/extension-sdk';
import { isValidClaudeExecutable, requestCancelDelegation } from './model';
import { closeRefresh, openRefresh, publishRefresh } from './refresh';
import manifest from './rox-extension.json';
import { DelegationCard, ProviderIconSlot, SettingsPage } from './views';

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
    providerIconSlot: ProviderIconSlot as Handler,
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
    if (!host.permissions.has('process.launch')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_process_launch_missing',
      });
    }
    const exe = String(
      host.settings.get<string>('executable-path') ?? 'claude'
    );
    if (!isValidClaudeExecutable(exe)) {
      issues.push({
        code: 'invalid_setting',
        messageKey: 'diag_executable_invalid',
      });
    }
    const grace = Number(host.settings.get<number>('dispose-grace-ms') ?? 3000);
    if (!Number.isFinite(grace) || grace < 500 || grace > 30000) {
      issues.push({
        code: 'invalid_setting',
        messageKey: 'diag_grace_invalid',
      });
    }
    return issues;
  },
});
