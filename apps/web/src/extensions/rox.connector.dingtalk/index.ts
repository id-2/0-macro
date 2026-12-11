// Web module of `rox.connector.dingtalk` v0.1.1 (D28).
// Adapted from @deepseek-ai/dsh-dingtalk (MIT, rev da0d9842).

import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import manifest from './rox-extension.json';
import { AccountSettingsPage, loadDingtalkAccount, ResultCard } from './views';

let permDispose: Dispose | undefined;

export function dingtalkListenerCount(): number {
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
        host.log.warn('dingtalk_process_launch_revoked');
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
    const account = await loadDingtalkAccount(host);
    if (account.state === 'not-installed') {
      problems.push({ code: 'cli_missing', messageKey: 'error_cli_missing' });
    } else if (account.state === 'signed-out') {
      problems.push({ code: 'auth_denied', messageKey: 'error_auth_denied' });
    }
    return problems;
  },
});
