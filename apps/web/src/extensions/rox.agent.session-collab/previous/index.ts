// Previous release (v0.1.0) web module of `rox.agent.session-collab` for rollback testing.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { closeRefresh, openRefresh, publishRefresh } from '../refresh';
import { CollabPanel, SettingsPage } from '../views';
import manifest from './rox-extension.json';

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
  async diagnose(host: Host) {
    return host.permissions.has('sessions.read') &&
      host.permissions.has('sessions.write')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_permission_denied' }];
  },
});
