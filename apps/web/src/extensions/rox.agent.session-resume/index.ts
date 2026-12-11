// Web module of `rox.agent.session-resume` (0.1.1).
// Adapted from @deepseek-ai/dsh-session-auto-resume (MIT); notices in
// extensions/rox.agent.session-resume/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import { isValidConcurrency } from './model';
import { closeRefresh, openRefresh, publishRefresh } from './refresh';
import manifest from './rox-extension.json';
import { RecoveryCard, RecoveryPanel, SettingsPage } from './views';

async function continueInterrupted(host: Host): Promise<void> {
  await host.ui.open('recovery-panel');
}

async function onSessionUpdated(_host: Host, _event: HostEvent): Promise<void> {
  publishRefresh();
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    recoveryCard: RecoveryCard as Handler,
    recoveryPanel: RecoveryPanel,
    continueInterrupted,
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
    const issues: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('sessions.read')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_sessions_read_missing',
      });
    }
    if (!host.permissions.has('sessions.write')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_sessions_write_missing',
      });
    }
    const concurrency = Number(host.settings.get<number>('concurrency') ?? 2);
    if (!isValidConcurrency(concurrency)) {
      issues.push({
        code: 'invalid_setting',
        messageKey: 'diag_concurrency_invalid',
      });
    }
    return issues;
  },
});
