// Web module of `rox.agent.action-review` (0.1.0 previous release).

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import { closeRefresh, openRefresh, publishRefresh } from '../refresh';
import { ReviewCard, ReviewPanel, SettingsPage } from '../views';
import manifest from './rox-extension.json';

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
    if (!host.permissions.has('model.call')) {
      issues.push({
        code: 'permission_revoked',
        messageKey: 'diag_model_call_missing',
      });
    }
    return issues;
  },
});
