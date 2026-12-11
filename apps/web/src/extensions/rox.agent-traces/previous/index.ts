// Previous release (0.1.0) web module for `rox.agent-traces` (rollback target).
import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { closeTraceHub, notifyTraceRefresh, openTraceHub } from '../core/store';
import { SettingsPage, TracePanel } from '../views';
import manifestJson from './rox-extension.json';

async function openTraceAction(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  if (!host.permissions.has('sessions.read')) {
    host.ui.toast('error_no_permission');
    return;
  }
  await host.ui.open('trace', objects[0]);
}

async function openTraceCommand(host: Host): Promise<void> {
  if (!host.permissions.has('sessions.read')) {
    host.ui.toast('error_no_permission');
    return;
  }
  await host.ui.open('trace');
}

async function onSessionUpdated(
  host: Host,
  event: HostEvent<{ sessionId?: string }>
): Promise<void> {
  if (host.context.signal.aborted || !host.permissions.has('sessions.read'))
    return;
  const sessionId = event.payload.sessionId;
  if (sessionId) notifyTraceRefresh(sessionId);
}

export default defineExtension(manifestJson as unknown as ExtensionManifest, {
  handlers: {
    tracePanel: TracePanel,
    openTraceAction,
    openTraceCommand,
    settingsPage: SettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate() {
    openTraceHub();
  },
  deactivate() {
    closeTraceHub();
  },
  async diagnose(host) {
    return host.permissions.has('sessions.read')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_no_permission' }];
  },
});
