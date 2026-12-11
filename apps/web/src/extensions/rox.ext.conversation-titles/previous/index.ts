// Previous release (v0.1.0) web module of `rox.ext.conversation-titles` for rollback testing.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { pinTitle } from '../model';
import { closeRefresh, openRefresh, publishRefresh } from '../refresh';
import { SettingsPage } from '../views';
import manifest from './rox-extension.json';

async function refreshTitleCommand(host: Host): Promise<void> {
  host.ui.toast('ui_title_unchanged');
}

async function pinTitleAction(host: Host, objects: ObjectRef[]): Promise<void> {
  const target = objects[0];
  if (!target) return;
  await pinTitle(host, target.id);
  host.ui.toast('ui_title_pinned_toast');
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
    refreshTitleCommand,
    pinTitleAction,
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
    return host.permissions.has('model.call')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_permission_denied' }];
  },
});
