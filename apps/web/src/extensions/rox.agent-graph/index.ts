// Web module for `rox.agent-graph` (version 0.1.1).
//
// Adapted from nathancolgate/bb-plugin-agent-graph (MIT, Copyright (c) 2026
// Nathan Colgate) at commit da50e63e063a147aa57041aa9e4664cc4e2f6406.
// Notices: extensions/rox.agent-graph/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
  type SessionSnapshot,
} from '@rox-one/extension-sdk';
import type { NodeStatus } from './core/layout';
import type {
  GraphEvent,
  GraphEventKind,
  VisibilityPolicy,
} from './core/reducer';
import {
  closeGraphHub,
  getGraphHub,
  hydrateGraphFromHost,
  openGraphHub,
} from './core/store';
import manifestJson from './rox-extension.json';
import {
  AgentGraphOverviewPanel,
  AgentGraphPanel,
  SettingsPage,
} from './views';

export type {
  GraphEvent,
  GraphSnapshot,
  VisibilityPolicy,
} from './core/reducer';
export { reduceGraphEvents } from './core/reducer';
export { deletePackageData } from './core/store';

interface SessionUpdatePayload {
  readonly eventKind?: GraphEventKind;
  readonly sessionId?: string;
  readonly parentSessionId?: string;
  readonly parentRunId?: string;
  readonly taskId?: string;
  readonly runId?: string;
  readonly callId?: string;
  readonly label?: string;
  readonly sublabel?: string;
  readonly status?: NodeStatus;
  readonly visible?: boolean;
}

const VALID_STATUSES: ReadonlySet<string> = new Set([
  'running',
  'waiting',
  'queued',
  'done',
  'failed',
  'cancelled',
  'idle',
]);

function normalizeStatus(raw?: string): NodeStatus {
  if (raw === 'starting' || raw === 'stopping') return 'running';
  if (raw && VALID_STATUSES.has(raw)) return raw as NodeStatus;
  if (raw === 'closed' || raw === 'completed') return 'done';
  if (raw === 'error') return 'failed';
  return 'idle';
}

async function openGraphAction(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  if (!host.permissions.has('sessions.read')) {
    host.ui.toast('error_no_permission');
    return;
  }
  const target = objects[0];
  await host.ui.open('agent-graph', target);
}

async function openGraphCommand(host: Host): Promise<void> {
  if (!host.permissions.has('sessions.read')) {
    host.ui.toast('error_no_permission');
    return;
  }
  await host.ui.open('agent-graph-overview');
}

async function onSessionUpdated(
  host: Host,
  event: HostEvent<SessionUpdatePayload>
): Promise<void> {
  if (host.context.signal.aborted || !host.permissions.has('sessions.read'))
    return;
  const hub = getGraphHub();
  if (!hub) return;

  const p = event.payload;
  const sessionId =
    p.sessionId ??
    (event.subject?.type === 'agent-session' ? event.subject.id : undefined);
  const taskId =
    p.taskId ?? (event.subject?.type === 'task' ? event.subject.id : undefined);

  // Check visibility via the host before ingesting any session node.
  const visibleSessions = new Map<string, SessionSnapshot>();
  const checkSession = async (id: string | undefined): Promise<boolean> => {
    if (!id) return true;
    if (p.visible === false) return false;
    try {
      const snapshot = await host.data.sessions.get(id);
      visibleSessions.set(id, snapshot);
      return true;
    } catch {
      return false;
    }
  };

  if (!(await checkSession(sessionId))) return;
  const derivedParentId =
    p.parentSessionId ??
    (sessionId ? visibleSessions.get(sessionId)?.actingSessionId : undefined);
  let safeParentSessionId: string | undefined;
  if (derivedParentId) {
    if (await checkSession(derivedParentId)) {
      safeParentSessionId = derivedParentId;
    } else if (p.parentSessionId !== undefined) {
      // Explicit hidden parent in event payload drops the event without leaking existence.
      return;
    }
  }

  const visibility: VisibilityPolicy = {
    canViewSession: (id) => visibleSessions.has(id),
  };

  const rawTitle =
    p.label ??
    event.subject?.title ??
    (sessionId ? visibleSessions.get(sessionId)?.ref.title : undefined);
  const label =
    host.context.locale === 'ru' && rawTitle === 'Agent Session'
      ? 'Сессия агента'
      : rawTitle;
  let status = normalizeStatus(p.status);
  if (
    status === 'idle' &&
    sessionId &&
    hub.state.nodes.get(sessionId)?.status === 'running'
  ) {
    status = 'done';
  }

  const graphEvent: GraphEvent = {
    eventId: event.eventId,
    kind: p.eventKind ?? 'session.updated',
    occurredAt: event.occurredAt,
    sessionId,
    parentSessionId: safeParentSessionId,
    parentRunId: p.parentRunId,
    taskId,
    runId: p.runId,
    callId: p.callId,
    label,
    sublabel: p.sublabel,
    status,
  };

  hub.ingest(graphEvent, visibility);
  if (sessionId && typeof host.data?.sessions?.journal === 'function') {
    hydrateGraphFromHost(host, sessionId).catch(() => {});
  }
}

async function diagnose(
  host: Host
): Promise<{ code: string; messageKey: string }[]> {
  const problems: { code: string; messageKey: string }[] = [];
  if (!host.permissions.has('sessions.read')) {
    problems.push({
      code: 'permission_revoked',
      messageKey: 'error_no_permission',
    });
  }
  if (!host.permissions.has('tasks.read')) {
    problems.push({
      code: 'permission_revoked',
      messageKey: 'error_no_task_permission',
    });
  }
  return problems;
}

export default defineExtension(manifestJson as unknown as ExtensionManifest, {
  handlers: {
    agentGraphPanel: AgentGraphPanel,
    agentGraphOverviewPanel: AgentGraphOverviewPanel,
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
  diagnose,
});
