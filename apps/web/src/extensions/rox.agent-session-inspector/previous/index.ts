// Previous release (0.1.0) web module for `rox.agent-session-inspector` (rollback target).
import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import {
  closeInspectorHub,
  notifyInspectorRefresh,
  openInspectorHub,
} from '../core/store';
import { InspectorPanel, SettingsPage } from '../views';
import manifestJson from './rox-extension.json';

async function openInInspectorAction(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  if (!host.permissions.has('sessions.read')) {
    host.ui.toast('error_no_permission');
    return;
  }
  await host.ui.open('inspector', objects[0]);
}

async function exportDiagnosticsCommand(host: Host): Promise<void> {
  if (!host.permissions.has('sessions.read')) {
    host.ui.toast('error_no_permission');
    return;
  }
  await host.ui.open('inspector');
}

async function onSessionUpdated(
  host: Host,
  event: HostEvent<{ sessionId?: string }>
): Promise<void> {
  if (host.context.signal.aborted || !host.permissions.has('sessions.read'))
    return;
  const sessionId = event.payload.sessionId;
  if (sessionId) notifyInspectorRefresh(sessionId);
}

export default defineExtension(manifestJson as unknown as ExtensionManifest, {
  handlers: {
    inspectorPanel: InspectorPanel,
    openInInspectorAction,
    exportDiagnosticsCommand,
    settingsPage: SettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate() {
    openInspectorHub();
  },
  deactivate() {
    closeInspectorHub();
  },
  async diagnose(host) {
    return host.permissions.has('sessions.read')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_no_permission' }];
  },
});
