// Web module of `rox.project-memory` 0.1.1 (current release).
// Adapted from bb `plugins/memory` (MIT); notices in `extensions/rox.project-memory/NOTICE`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import manifest from './rox-extension.json';
import { MemoryPanel, MemorySettingsPage } from './views';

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
  activate() {},
  deactivate() {},
  async diagnose(host: Host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('sessions.read')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'error_permission_denied',
      });
    }
    return problems;
  },
});
