// Web module of `rox.session-handoff` 0.1.1 (current release).
// Adapted from `bb-plugin-handoff` (MIT); notices in `extensions/rox.session-handoff/NOTICE`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import manifest from './rox-extension.json';
import { HandoffCard, HandoffPanel, HandoffSettingsPage } from './views';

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
  activate() {},
  deactivate() {},
  async diagnose(host: Host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (
      !host.permissions.has('sessions.read') ||
      !host.permissions.has('sessions.start')
    ) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'error_permission_denied',
      });
    }
    return problems;
  },
});
