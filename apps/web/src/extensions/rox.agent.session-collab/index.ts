// Web module of `rox.agent.session-collab` (v0.1.1, D14).
// Server handlers run in `crates/extension_packages/src/session_collab`.
// Adapted from @deepseek-ai/dsh-experimental-liveshare (MIT, rev da0d9842).

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { deleteExtensionData } from './model';
import { closeRefresh, openRefresh, publishRefresh } from './refresh';
import manifest from './rox-extension.json';
import { CollabPanel, SettingsPage } from './views';

async function openCollaborate(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  await host.ui.open('collab-panel', objects[0]);
}

async function forkSessionCommand(host: Host): Promise<void> {
  await host.ui.open('collab-panel');
}

function onSessionUpdated(
  _host: Host,
  event: HostEvent<{ sessionId?: string }>
): void {
  if (typeof event.payload.sessionId === 'string') {
    publishRefresh(event.payload.sessionId);
  }
}

export async function diagnose(
  host: Host
): Promise<{ code: string; messageKey: string }[]> {
  const problems: { code: string; messageKey: string }[] = [];
  if (
    !host.permissions.has('sessions.read') ||
    !host.permissions.has('sessions.write') ||
    !host.permissions.has('sessions.start')
  ) {
    problems.push({
      code: 'permission_revoked',
      messageKey: 'error_permission_denied',
    });
  }
  const ttl = host.settings.get<number>('share-ttl-hours');
  const maxShares = host.settings.get<number>('max-active-shares');
  if (
    typeof ttl !== 'number' ||
    ttl < 0 ||
    ttl > 720 ||
    typeof maxShares !== 'number' ||
    maxShares < 1 ||
    maxShares > 100
  ) {
    problems.push({
      code: 'invalid_input',
      messageKey: 'error_invalid_settings',
    });
  }
  return problems;
}

export { deleteExtensionData };

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    openCollaborate,
    collabPanel: CollabPanel as Handler,
    forkSessionCommand,
    settingsPage: SettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate() {
    openRefresh();
  },
  deactivate() {
    closeRefresh();
  },
  diagnose,
});
