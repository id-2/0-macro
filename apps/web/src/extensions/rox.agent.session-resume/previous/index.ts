// Web module of `rox.agent.session-resume` (0.1.0 previous release).

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import { closeRefresh, openRefresh, publishRefresh } from '../refresh';
import { RecoveryCard, RecoveryPanel, SettingsPage } from '../views';
import manifest from './rox-extension.json';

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
    if (!host.permissions.has('sessions.write')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_sessions_write_missing',
      });
    }
    return issues;
  },
});
