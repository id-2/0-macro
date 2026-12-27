// Web module of `rox.agent.action-review` (0.1.1).
// Adapted from @deepseek-ai/dsh-experimental-auto-review (MIT); notices in
// extensions/rox.agent.action-review/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@rox-one/extension-sdk';
import { closeRefresh, openRefresh, publishRefresh } from './refresh';
import manifest from './rox-extension.json';
import {
  ApprovalDetailSlot,
  ReviewCard,
  ReviewPanel,
  SettingsPage,
} from './views';

async function onSessionUpdated(
  _host: Host,
  event: HostEvent<{ sessionId?: string }>
): Promise<void> {
  const sessionId = event.payload.sessionId;
  if (!sessionId) return;
  publishRefresh(sessionId);
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    reviewCard: ReviewCard as Handler,
    reviewPanel: ReviewPanel,
    settingsPage: SettingsPage,
    approvalDetailSlot: ApprovalDetailSlot as Handler,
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
    if (!host.permissions.has('model.call')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_model_call_missing',
      });
    }
    return issues;
  },
});
