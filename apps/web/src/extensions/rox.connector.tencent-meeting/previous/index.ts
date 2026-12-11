// Previous release `0.1.0` web module of `rox.connector.tencent-meeting`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
} from '@macro-inc/extension-sdk';
import { AccountSettingsPage, ResultCard } from '../views';
import manifest from './rox-extension.json';

async function onSessionUpdated(): Promise<void> {}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    accountSettingsPage: AccountSettingsPage,
    resultCard: ResultCard as Handler,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  async diagnose(host) {
    return host.permissions.has('process.launch')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_revoked' }];
  },
});
