// Web module of `rox.ext.linear` v0.2 (D17 + cycle/issue/view browser).
// Adapted from @deepseek-ai/dsh-linear (MIT); notices in extensions/rox.ext.linear/NOTICE.

import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@rox-one/extension-sdk';
import { diagnoseLinear } from './model';
import manifest from './rox-extension.json';
import {
  clearLinearListeners,
  LinearBrowserPanel,
  LinearIssueCard,
  LinearSettingsPage,
  notifyLinearRefresh,
} from './views';

let permUnsub: Dispose | undefined;
const sessionCache = new Set<string>();

async function openIssueCommand(host: Host): Promise<void> {
  if (!host.permissions.has('connections.use')) {
    host.ui.toast('error_consent_revoked');
    return;
  }
  await host.ui.open('linear-browser');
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
    notifyLinearRefresh();
  }
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    linearBrowserPanel: LinearBrowserPanel,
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
    clearLinearListeners();
  },
  diagnose: diagnoseLinear,
});
