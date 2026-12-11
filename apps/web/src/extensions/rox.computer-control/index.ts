// Web module of `rox.computer-control` v0.1.1 (D24).
// Adapted from @deepseek-ai/dsh-cua-bundle (MIT, rev da0d9842).

import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import { revokeActiveLease } from './model';
import manifest from './rox-extension.json';
import { SettingsPage, WindowRequestCard } from './views';

let permDispose: Dispose | undefined;
let activeRefreshCount = 0;

export function webListenerCount(): number {
  return permDispose ? 1 : 0;
}

export function sessionUpdateCount(): number {
  return activeRefreshCount;
}

async function stopControl(host: Host): Promise<void> {
  await revokeActiveLease(host);
}

async function onSessionUpdated(
  host: Host,
  event: HostEvent<{ sessionId?: string }>
): Promise<void> {
  if (host.context.signal.aborted || !event.payload.sessionId) return;
  activeRefreshCount += 1;
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    settingsPage: SettingsPage,
    windowRequestCard: WindowRequestCard as Handler,
    stopControl,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate(host) {
    activeRefreshCount = 0;
    permDispose = host.permissions.onChange(async () => {
      if (!host.permissions.has('computer.control')) {
        await revokeActiveLease(host);
      }
    });
  },
  async deactivate(host) {
    permDispose?.();
    permDispose = undefined;
    activeRefreshCount = 0;
    await revokeActiveLease(host);
  },
  async diagnose(host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('computer.control')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'error_lease_revoked',
      });
    }
    if (!host.permissions.has('sessions.read')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'error_helper_unavailable',
      });
    }
    return problems;
  },
});
