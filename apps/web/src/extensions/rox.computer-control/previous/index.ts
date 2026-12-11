// Previous release `0.1.0` web module of `rox.computer-control` for rollback verification.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
} from '@macro-inc/extension-sdk';
import { revokeActiveLease } from '../model';
import { SettingsPage, WindowRequestCard } from '../views';
import manifest from './rox-extension.json';

async function stopControl(host: Host): Promise<void> {
  await revokeActiveLease(host);
}

async function onSessionUpdated(): Promise<void> {}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    settingsPage: SettingsPage,
    windowRequestCard: WindowRequestCard as Handler,
    stopControl,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  async deactivate(host) {
    await revokeActiveLease(host);
  },
  async diagnose(host) {
    return host.permissions.has('computer.control')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_lease_revoked' }];
  },
});
