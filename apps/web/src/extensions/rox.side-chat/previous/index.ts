// Previous release (v0.1.0) web module of `rox.side-chat` for rollback testing.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { closeRefresh, openRefresh, publishRefresh } from '../refresh';
import { SettingsPage, SideListPanel, SidePanePanel } from '../views';
import manifest from './rox-extension.json';

async function runSideCommand(host: Host): Promise<void> {
  await host.ui.open('side-pane');
}

async function branchHereAction(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  await host.ui.open('side-pane', objects[0]);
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
    runSideCommand,
    branchHereAction,
    sidePanePanel: SidePanePanel as Handler,
    sideListPanel: SideListPanel,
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
      host.permissions.has('sessions.start')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_permission_denied' }];
  },
});
