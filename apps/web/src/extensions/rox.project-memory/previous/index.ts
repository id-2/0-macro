// Previous release `0.1.0` web module of `rox.project-memory` (rollback target).

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { MemoryPanel, MemorySettingsPage } from '../views';
import manifest from './rox-extension.json';

async function rememberMessage(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  const msg = objects[0];
  if (!msg) return;
  await host.ui.open('project-memory', msg);
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    memoryPanel: MemoryPanel,
    rememberMessage: rememberMessage as Handler,
    settingsPage: MemorySettingsPage,
  },
  async diagnose(host: Host) {
    return host.permissions.has('sessions.read')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_permission_denied' }];
  },
});
