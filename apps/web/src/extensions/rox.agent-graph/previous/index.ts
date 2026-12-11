// Previous release (0.1.0) web module for `rox.agent-graph` (rollback target).
import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { closeGraphHub, getGraphHub, openGraphHub } from '../core/store';
import { AgentGraphPanel, SettingsPage } from '../views';
import manifestJson from './rox-extension.json';

async function openGraphAction(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  if (!host.permissions.has('sessions.read')) {
    host.ui.toast('error_no_permission');
    return;
  }
  await host.ui.open('agent-graph', objects[0]);
}

async function openGraphCommand(host: Host): Promise<void> {
  if (!host.permissions.has('sessions.read')) {
    host.ui.toast('error_no_permission');
    return;
  }
  await host.ui.open('agent-graph');
}

async function onSessionUpdated(
  host: Host,
  event: HostEvent<{ sessionId?: string; status?: string }>
): Promise<void> {
  if (host.context.signal.aborted || !host.permissions.has('sessions.read'))
    return;
  const hub = getGraphHub();
  const sessionId = event.payload.sessionId;
  if (!hub || !sessionId) return;
  try {
    await host.data.sessions.get(sessionId);
  } catch {
    return;
  }
  hub.ingest(
    {
      eventId: event.eventId,
      kind: 'session.updated',
      occurredAt: event.occurredAt,
      sessionId,
      label: event.subject?.title ?? sessionId,
      status: event.payload.status === 'closed' ? 'done' : 'running',
    },
    { canViewSession: (id) => id === sessionId }
  );
}

export default defineExtension(manifestJson as unknown as ExtensionManifest, {
  handlers: {
    agentGraphPanel: AgentGraphPanel,
    openGraphAction,
    openGraphCommand,
    settingsPage: SettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate() {
    openGraphHub();
  },
  deactivate() {
    closeGraphHub();
  },
  async diagnose(host) {
    return host.permissions.has('sessions.read')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_no_permission' }];
  },
});
