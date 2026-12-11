// Web module of `rox.connector.tencent-meeting` v0.1.1 (D30).
// Adapted from @deepseek-ai/dsh-tencent-meeting (MIT, rev da0d9842).

import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import manifest from './rox-extension.json';
import { AccountSettingsPage, loadTmeetAccount, ResultCard } from './views';

let permDispose: Dispose | undefined;

export function tmeetListenerCount(): number {
  return permDispose ? 1 : 0;
}

async function onSessionUpdated(
  host: Host,
  event: HostEvent<{ sessionId?: string }>
): Promise<void> {
  if (host.context.signal.aborted || !event.payload.sessionId) return;
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    accountSettingsPage: AccountSettingsPage,
    resultCard: ResultCard as Handler,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate(host) {
    permDispose = host.permissions.onChange(() => {
      if (!host.permissions.has('process.launch')) {
        host.log.warn('tmeet_process_launch_revoked');
      }
    });
  },
  deactivate() {
    permDispose?.();
    permDispose = undefined;
  },
  async diagnose(host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('process.launch')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'error_revoked',
      });
    }
    const account = await loadTmeetAccount(host);
    if (account.state === 'not-installed') {
      problems.push({ code: 'cli_missing', messageKey: 'error_cli_missing' });
    }
    return problems;
  },
});
