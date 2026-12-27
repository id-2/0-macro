// Per-activation live graph store & preference storage for `rox.agent-graph`.
//
// Graph nodes live in memory only for the duration of an activation and are
// discarded on deactivate. View preferences and editable project areas live in
// `host.storage` under `prefs/` so they survive disable/re-enable and are
// cleared together by `deletePackageData`.

import type { Host, ObjectRef, SessionSnapshot } from '@rox-one/extension-sdk';
import type { GraphNode } from './layout';
import {
  applyGraphEvent,
  createGraphState,
  type GraphEvent,
  type GraphReducerState,
  type GraphSnapshot,
  snapshotGraph,
  type VisibilityPolicy,
} from './reducer';

export const VIEW_PREFS_KEY = 'prefs/view';
export const PROJECT_AREAS_KEY = 'prefs/project-areas';

export interface ViewPreferences {
  readonly colorBy: 'type' | 'status';
  readonly activeOnly: boolean;
  readonly collapsedIds: readonly string[];
}

export interface ProjectArea {
  readonly id: string;
  readonly name: string;
  readonly description?: string;
  readonly nodeIds: readonly string[];
}

export const DEFAULT_VIEW_PREFS: ViewPreferences = {
  colorBy: 'type',
  activeOnly: false,
  collapsedIds: [],
};

type Listener = (snapshot: GraphSnapshot) => void;

export interface LiveGraphHub {
  readonly state: GraphReducerState;
  readonly listeners: Set<Listener>;
  ingest(event: GraphEvent, visibility: VisibilityPolicy): boolean;
  snapshot(visibility?: VisibilityPolicy): GraphSnapshot;
  subscribe(listener: Listener): () => void;
}

let activeHub: LiveGraphHub | undefined;

export function openGraphHub(): LiveGraphHub {
  const state = createGraphState();
  const listeners = new Set<Listener>();
  const hub: LiveGraphHub = {
    state,
    listeners,
    ingest(event, visibility) {
      const changed = applyGraphEvent(state, event, visibility);
      if (changed) {
        const snap = snapshotGraph(state, visibility);
        for (const listener of listeners) listener(snap);
      }
      return changed;
    },
    snapshot(visibility) {
      return snapshotGraph(state, visibility);
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
  activeHub = hub;
  return hub;
}

export function getGraphHub(): LiveGraphHub | undefined {
  return activeHub;
}

export function listenerCount(): number {
  return activeHub?.listeners.size ?? 0;
}

export function closeGraphHub(): void {
  if (!activeHub) return;
  activeHub.listeners.clear();
  activeHub.state.nodes.clear();
  activeHub.state.seenEventIds.clear();
  activeHub = undefined;
}

export async function loadViewPreferences(
  host: Host
): Promise<ViewPreferences> {
  const stored =
    await host.storage.get<Partial<ViewPreferences>>(VIEW_PREFS_KEY);
  const settingColor = host.settings.get<string>('color-by');
  const defaultColor = settingColor === 'status' ? 'status' : 'type';
  if (!stored?.value) {
    return { ...DEFAULT_VIEW_PREFS, colorBy: defaultColor };
  }
  return {
    colorBy:
      stored.value.colorBy === 'status'
        ? 'status'
        : stored.value.colorBy === 'type'
          ? 'type'
          : defaultColor,
    activeOnly: Boolean(stored.value.activeOnly),
    collapsedIds: Array.isArray(stored.value.collapsedIds)
      ? stored.value.collapsedIds.filter(
          (id): id is string => typeof id === 'string'
        )
      : [],
  };
}

export async function saveViewPreferences(
  host: Host,
  prefs: ViewPreferences
): Promise<void> {
  await host.storage.set(VIEW_PREFS_KEY, prefs);
}

function normalizeProjectAreas(raw: unknown): ProjectArea[] {
  if (!Array.isArray(raw)) return [];
  const areas: ProjectArea[] = [];
  for (const item of raw) {
    if (typeof item !== 'object' || item === null) continue;
    const obj = item as Record<string, unknown>;
    if (typeof obj.id !== 'string' || obj.id.trim().length === 0) continue;
    if (typeof obj.name !== 'string' || obj.name.trim().length === 0) continue;
    const description =
      typeof obj.description === 'string' && obj.description.trim().length > 0
        ? obj.description.trim()
        : undefined;
    const nodeIds = Array.isArray(obj.nodeIds)
      ? obj.nodeIds.filter((id): id is string => typeof id === 'string')
      : [];
    areas.push({
      id: obj.id.trim(),
      name: obj.name.trim(),
      ...(description ? { description } : {}),
      nodeIds: [...new Set(nodeIds)],
    });
  }
  return areas;
}

export async function loadProjectAreas(host: Host): Promise<ProjectArea[]> {
  try {
    const stored = await host.storage.get<ProjectArea[]>(PROJECT_AREAS_KEY);
    return normalizeProjectAreas(stored?.value);
  } catch {
    return [];
  }
}

export async function saveProjectAreas(
  host: Host,
  areas: readonly ProjectArea[]
): Promise<ProjectArea[]> {
  const normalized = normalizeProjectAreas(areas);
  await host.storage.set(PROJECT_AREAS_KEY, normalized);
  return normalized;
}

/** Clears all package-owned preference keys (including project areas) on explicit `delete-data`. */
export async function deletePackageData(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'prefs/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}

function normalizeGraphStatus(raw?: string): GraphEvent['status'] {
  switch (raw) {
    case 'starting':
    case 'stopping':
    case 'running':
      return 'running';
    case 'waiting':
    case 'queued':
    case 'done':
    case 'failed':
    case 'cancelled':
    case 'idle':
      return raw;
    case 'closed':
    case 'completed':
      return 'done';
    case 'error':
      return 'failed';
    default:
      return 'idle';
  }
}

function sessionLabel(host: Host, session: SessionSnapshot): string {
  const rawTitle = session.ref.title ?? session.ref.id;
  return host.context.locale === 'ru' && rawTitle === 'Agent Session'
    ? 'Сессия агента'
    : rawTitle;
}

function ingestSessionSnapshot(
  hub: LiveGraphHub,
  host: Host,
  session: SessionSnapshot,
  visibleSessions: ReadonlySet<string>,
  visibility: VisibilityPolicy
): void {
  const label = sessionLabel(host, session);
  let status = normalizeGraphStatus(session.status);
  if (
    status === 'idle' &&
    hub.state.nodes.get(session.ref.id)?.status === 'running'
  ) {
    status = 'done';
  }
  const parentId = session.actingSessionId;
  const safeParentSessionId =
    parentId && visibleSessions.has(parentId) ? parentId : undefined;
  hub.ingest(
    {
      eventId: `hydrate-session:${session.ref.id}:${status}:${label}:${safeParentSessionId ?? ''}`,
      kind: safeParentSessionId ? 'session.delegated' : 'session.started',
      occurredAt:
        (session as { createdAt?: string }).createdAt ??
        new Date().toISOString(),
      sessionId: session.ref.id,
      parentSessionId: safeParentSessionId,
      taskId: session.taskId,
      label,
      status,
    },
    visibility
  );
}

export async function hydrateGraphFromHost(
  host: Host,
  scopeSessionId?: string
): Promise<void> {
  const hub = activeHub;
  if (
    !hub ||
    host.context.signal.aborted ||
    !host.permissions.has('sessions.read')
  ) {
    return;
  }
  const visibleSessions = new Set<string>();
  const visibility: VisibilityPolicy = {
    canViewSession: (id) => visibleSessions.has(id),
  };

  try {
    const listFn = host.data?.sessions?.list;
    const listedSessions: SessionSnapshot[] = [];
    if (listFn) {
      const sessions = await listFn({ limit: 50 });
      if (host.context.signal.aborted) return;
      if (Array.isArray(sessions)) {
        // Collect visibility set first so parent/child session edges survive arbitrary order.
        for (const s of sessions) {
          visibleSessions.add(s.ref.id);
          listedSessions.push(s);
        }
        for (const s of listedSessions) {
          ingestSessionSnapshot(hub, host, s, visibleSessions, visibility);
        }
      }
    }

    if (scopeSessionId && host.data?.sessions?.get) {
      if (!visibleSessions.has(scopeSessionId)) {
        const current = await host.data.sessions.get(scopeSessionId);
        if (host.context.signal.aborted) return;
        visibleSessions.add(current.ref.id);
        if (
          current.actingSessionId &&
          !visibleSessions.has(current.actingSessionId)
        ) {
          try {
            const parent = await host.data.sessions.get(
              current.actingSessionId
            );
            if (!host.context.signal.aborted) {
              visibleSessions.add(parent.ref.id);
              ingestSessionSnapshot(
                hub,
                host,
                parent,
                visibleSessions,
                visibility
              );
            }
          } catch {
            // Hidden parent stays omitted without dropping the visible child.
          }
        }
        ingestSessionSnapshot(hub, host, current, visibleSessions, visibility);
      }
      if (host.data?.sessions?.journal) {
        const journal = await host.data.sessions.journal(scopeSessionId);
        if (host.context.signal.aborted) return;
        let lastLifecycle:
          | { entryId: string; at: string; status: 'done' | 'failed' }
          | undefined;
        for (const entry of journal) {
          if (entry.kind === 'tool_call' && entry.toolCallId) {
            hub.ingest(
              {
                eventId: `hydrate-tool:${entry.entryId}`,
                kind: 'tool.started',
                occurredAt: entry.at,
                sessionId: scopeSessionId,
                callId: entry.toolCallId,
                label: entry.toolName ?? 'tool',
                status: normalizeGraphStatus(entry.status ?? 'running'),
              },
              visibility
            );
          } else if (entry.kind === 'tool_result' && entry.toolCallId) {
            hub.ingest(
              {
                eventId: `hydrate-tool-end:${entry.entryId}`,
                kind: 'tool.finished',
                occurredAt: entry.at,
                sessionId: scopeSessionId,
                callId: entry.toolCallId,
                status: normalizeGraphStatus(entry.status ?? 'done'),
              },
              visibility
            );
          } else if (entry.kind === 'lifecycle') {
            if (entry.status === 'completed' || entry.status === 'done') {
              lastLifecycle = {
                entryId: entry.entryId,
                at: entry.at,
                status: 'done',
              };
            } else if (entry.status === 'failed' || entry.status === 'error') {
              lastLifecycle = {
                entryId: entry.entryId,
                at: entry.at,
                status: 'failed',
              };
            }
          }
        }
        if (lastLifecycle) {
          hub.ingest(
            {
              eventId: `hydrate-session-lifecycle:${scopeSessionId}:${lastLifecycle.entryId}`,
              kind: 'session.updated',
              occurredAt: lastLifecycle.at,
              sessionId: scopeSessionId,
              status: lastLifecycle.status,
            },
            visibility
          );
        }
      }
    }
  } catch {
    // Keep existing snapshot if host calls are unavailable.
  }
}

/**
 * Navigates to the source object (session or task) for a graph node.
 * Verifies visibility via `sessions.get` / `tasks.get` before opening.
 */
export async function openNodeSource(
  host: Host,
  node: GraphNode
): Promise<{ navigatedTo: ObjectRef; anchorNodeId: string }> {
  if (node.sourceRefType === 'task' && node.sourceRefId) {
    const task = await host.data.tasks.get(node.sourceRefId);
    await host.ui.open('agent-graph', task.ref);
    return { navigatedTo: task.ref, anchorNodeId: node.id };
  }
  const sessionId = node.sessionId ?? node.sourceRefId;
  if (!sessionId) {
    throw new Error('error_source_unavailable');
  }
  const session = await host.data.sessions.get(sessionId);
  await host.ui.open('agent-graph', session.ref);
  return { navigatedTo: session.ref, anchorNodeId: node.id };
}
