// Web module of `rox.ext.linear` v0.1.1 (D17).
// Adapted from @deepseek-ai/dsh-linear (MIT); notices in extensions/rox.ext.linear/NOTICE.

import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import { diagnoseLinear } from './model';
import manifest from './rox-extension.json';
import { LinearIssueCard, LinearSettingsPage } from './views';

let permUnsub: Dispose | undefined;
const sessionCache = new Set<string>();

async function openIssueCommand(host: Host): Promise<void> {
  if (!host.permissions.has('connections.use')) {
    host.ui.toast('error_consent_revoked');
    return;
  }
  host.ui.toast('action_open_issue');
}

async function onSessionUpdated(
  host: Host,
  event: HostEvent<{ sessionId?: string }>
): Promise<void> {
  if (!host.permissions.has('connections.use')) {
    sessionCache.clear();
    return;
  }
  if (typeof event.payload.sessionId === 'string') {
    sessionCache.add(event.payload.sessionId);
  }
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    issueCard: LinearIssueCard as Handler,
    openIssueCommand,
    linearSettings: LinearSettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate(host) {
    permUnsub = host.permissions.onChange(() => {
      if (!host.permissions.has('connections.use')) {
        sessionCache.clear();
      }
    });
  },
  deactivate() {
    permUnsub?.();
    permUnsub = undefined;
    sessionCache.clear();
  },
  diagnose: diagnoseLinear,
});
