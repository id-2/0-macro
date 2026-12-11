// Previous release `0.1.0` web module of `rox.session-handoff` (rollback target).

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { HandoffCard, HandoffPanel, HandoffSettingsPage } from '../views';
import manifest from './rox-extension.json';

async function startHandoff(host: Host): Promise<void> {
  await host.ui.open('handoff');
}

async function handOffUpToHere(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  await host.ui.open('handoff', objects[0]);
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    handoffPanel: HandoffPanel,
    handOffUpToHere: handOffUpToHere as Handler,
    startHandoff,
    handoffCard: HandoffCard as Handler,
    settingsPage: HandoffSettingsPage,
  },
  async diagnose(host: Host) {
    return host.permissions.has('sessions.read') &&
      host.permissions.has('sessions.start')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_permission_denied' }];
  },
});
