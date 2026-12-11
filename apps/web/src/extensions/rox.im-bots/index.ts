// Web module of `rox.im-bots` v0.1.1 (D25).
// Adapted from @deepseek-ai/dsh-im-bundle (MIT, rev da0d9842).

import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import { isSimulatedPlatform, loadBots } from './model';
import manifest from './rox-extension.json';
import { BotsSettingsPage, ReplyCard } from './views';

let permDispose: Dispose | undefined;
let seenSessionUpdates = 0;

export function imBotListenerCount(): number {
  return permDispose ? 1 : 0;
}

async function checkBotSetup(host: Host): Promise<void> {
  const bots = await loadBots(host);
  const liveChannels = host.settings.get<boolean>('live-channels') === true;
  for (const bot of bots) {
    if (!isSimulatedPlatform(bot.platform) && !liveChannels) {
      host.ui.toast('error_live_disabled');
      return;
    }
  }
  host.ui.toast('state_running');
}

async function onSessionUpdated(
  host: Host,
  event: HostEvent<{ sessionId?: string }>
): Promise<void> {
  if (host.context.signal.aborted || !event.payload.sessionId) return;
  seenSessionUpdates += 1;
}

export function imBotUpdateCount(): number {
  return seenSessionUpdates;
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    botsSettingsPage: BotsSettingsPage,
    replyCard: ReplyCard as Handler,
    checkBotSetup,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate(host) {
    seenSessionUpdates = 0;
    permDispose = host.permissions.onChange(() => {
      if (!host.permissions.has('secrets.use')) {
        host.log.warn('im_bots_secrets_revoked');
      }
    });
  },
  deactivate() {
    permDispose?.();
    permDispose = undefined;
    seenSessionUpdates = 0;
  },
  async diagnose(host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('secrets.use')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'error_configuration',
      });
    }
    if (!host.permissions.has('sessions.start')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'error_permission',
      });
    }
    return problems;
  },
});
