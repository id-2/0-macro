// Previous release `0.1.0` web module of `rox.im-bots` for rollback verification.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
} from '@macro-inc/extension-sdk';
import { BotsSettingsPage, ReplyCard } from '../views';
import manifest from './rox-extension.json';

async function checkBotSetup(host: Host): Promise<void> {
  host.ui.toast('state_running');
}

async function onSessionUpdated(): Promise<void> {}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    botsSettingsPage: BotsSettingsPage,
    replyCard: ReplyCard as Handler,
    checkBotSetup,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  async diagnose(host) {
    return host.permissions.has('secrets.use')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_configuration' }];
  },
});
