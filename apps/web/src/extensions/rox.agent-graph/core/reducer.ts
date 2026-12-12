// Deterministic, order-independent, visibility-safe event reducer for `rox.agent-graph`.
//
// Invariants:
// 1. One node per run id (task, session, tool call, subagent run).
// 2. Duplicate events (same `eventId` or repeated transition) are idempotent.
// 3. Out-of-order delivery (e.g. finished before started, child before parent)
//    converges to the identical canonical graph.
// 4. Hidden sessions/tasks/branches are dropped before insertion; no node,
//    edge, label, or count ever reveals an invisible branch.

import type { GraphNode, NodeKind, NodeStatus } from './layout';

export const MAX_GRAPH_NODES = 1500;

export type GraphEventKind =
  | 'task.created'
  | 'task.updated'
  | 'session.started'
  | 'session.updated'
  | 'session.delegated'
  | 'tool.started'
  | 'tool.finished'
  | 'subagent.started'
  | 'subagent.finished';

export interface GraphEvent {
  readonly eventId: string;
  readonly kind: GraphEventKind;
  readonly occurredAt: string;
  readonly taskId?: string;
  readonly sessionId?: string;
  readonly parentSessionId?: string;
  readonly parentRunId?: string;
  readonly runId?: string;
  readonly callId?: string;
  readonly label?: string;
  readonly sublabel?: string;
  readonly status?: NodeStatus;
}

export interface VisibilityPolicy {
  readonly canViewSession: (sessionId: string) => boolean;
  readonly canViewTask?: (taskId: string) => boolean;
}

export interface GraphEdge {
  readonly id: string;
  readonly from: string;
  readonly to: string;
}

export interface GraphSnapshot {
  readonly nodes: readonly GraphNode[];
  readonly edges: readonly GraphEdge[];
  readonly truncated: boolean;
}

const STATUS_RANK: Readonly<Record<NodeStatus, number>> = {
  idle: 0,
  queued: 1,
  waiting: 2,
  running: 3,
  done: 4,
  failed: 5,
  cancelled: 5,
};

const KIND_ORDER: Readonly<Record<NodeKind, number>> = {
  task: 0,
  session: 1,
  turn: 2,
  subagent: 3,
  tool: 4,
  more: 5,
};

interface MutableNode {
  id: string;
  parentId: string | null;
  kind: NodeKind;
  label: string;
  sublabel: string;
  status: NodeStatus;
  sessionId: string | null;
  taskId: string | null;
  startedAt: string | null;
  completedAt: string | null;
  sourceRefType: 'agent-session' | 'task' | null;
  sourceRefId: string | null;
}

export interface GraphReducerState {
  readonly seenEventIds: Set<string>;
  readonly nodes: Map<string, MutableNode>;
  readonly maxNodes: number;
  truncated: boolean;
}

export function createGraphState(
  maxNodes = MAX_GRAPH_NODES
): GraphReducerState {
  return {
    seenEventIds: new Set<string>(),
    nodes: new Map<string, MutableNode>(),
    maxNodes,
    truncated: false,
  };
}

function mergeStatus(current: NodeStatus, incoming: NodeStatus): NodeStatus {
  // Terminal statuses win over active statuses regardless of delivery order.
  return STATUS_RANK[incoming] >= STATUS_RANK[current] ? incoming : current;
}

function earlierIso(a: string | null, b: string | null): string | null {
  if (a === null) return b;
  if (b === null) return a;
  return a <= b ? a : b;
}

function laterIso(a: string | null, b: string | null): string | null {
  if (a === null) return b;
  if (b === null) return a;
  return a >= b ? a : b;
}

function isEventVisible(
  event: GraphEvent,
  visibility: VisibilityPolicy
): boolean {
  if (
    event.sessionId !== undefined &&
    !visibility.canViewSession(event.sessionId)
  ) {
    return false;
  }
  if (
    event.parentSessionId !== undefined &&
    !visibility.canViewSession(event.parentSessionId)
  ) {
    return false;
  }
  if (
    event.taskId !== undefined &&
    visibility.canViewTask !== undefined &&
    !visibility.canViewTask(event.taskId)
  ) {
    return false;
  }
  return true;
}

function isPlaceholderLabel(label: string): boolean {
  return label === 'Agent Session' || label === 'Сессия агента';
}

function upsertNode(
  state: GraphReducerState,
  patch: {
    id: string;
    parentId?: string | null;
    kind: NodeKind;
    label?: string;
    sublabel?: string;
    status: NodeStatus;
    sessionId?: string | null;
    taskId?: string | null;
    startedAt?: string | null;
    completedAt?: string | null;
    sourceRefType?: 'agent-session' | 'task' | null;
    sourceRefId?: string | null;
  }
): void {
  const existing = state.nodes.get(patch.id);
  if (!existing) {
    if (state.nodes.size >= state.maxNodes) {
      state.truncated = true;
      return;
    }
    state.nodes.set(patch.id, {
      id: patch.id,
      parentId: patch.parentId ?? null,
      kind: patch.kind,
      label: patch.label ?? patch.id,
      sublabel: patch.sublabel ?? '',
      status: patch.status,
      sessionId: patch.sessionId ?? null,
      taskId: patch.taskId ?? null,
      startedAt: patch.startedAt ?? null,
      completedAt: patch.completedAt ?? null,
      sourceRefType: patch.sourceRefType ?? null,
      sourceRefId: patch.sourceRefId ?? null,
    });
    return;
  }

  // Prefer a concrete parent over null; never overwrite a concrete parent with null.
  if (patch.parentId !== undefined && patch.parentId !== null) {
    existing.parentId = patch.parentId;
  }
  if (patch.label !== undefined && patch.label.length > 0) {
    // Keep non-id, non-placeholder label deterministically when events arrive out of order.
    const existingIsPlaceholder = isPlaceholderLabel(existing.label);
    const patchIsPlaceholder = isPlaceholderLabel(patch.label);
    if (
      patchIsPlaceholder &&
      !existingIsPlaceholder &&
      existing.label !== existing.id
    ) {
      // Preserve real session/task title over generic placeholder titles.
    } else if (
      existing.label === existing.id ||
      (existingIsPlaceholder && !patchIsPlaceholder) ||
      patch.label.length >= existing.label.length
    ) {
      existing.label = patch.label;
    }
  }
  if (patch.sublabel !== undefined && patch.sublabel.length > 0) {
    if (
      existing.sublabel.length === 0 ||
      patch.sublabel.length >= existing.sublabel.length
    ) {
      existing.sublabel = patch.sublabel;
    }
  }
  existing.status = mergeStatus(existing.status, patch.status);
  if (patch.sessionId !== undefined && patch.sessionId !== null) {
    existing.sessionId = patch.sessionId;
  }
  if (patch.taskId !== undefined && patch.taskId !== null) {
    existing.taskId = patch.taskId;
  }
  existing.startedAt = earlierIso(existing.startedAt, patch.startedAt ?? null);
  existing.completedAt = laterIso(
    existing.completedAt,
    patch.completedAt ?? null
  );
  if (patch.sourceRefType !== undefined && patch.sourceRefType !== null) {
    existing.sourceRefType = patch.sourceRefType;
  }
  if (patch.sourceRefId !== undefined && patch.sourceRefId !== null) {
    existing.sourceRefId = patch.sourceRefId;
  }
}

export function applyGraphEvent(
  state: GraphReducerState,
  event: GraphEvent,
  visibility: VisibilityPolicy
): boolean {
  if (state.seenEventIds.has(event.eventId)) return false;
  if (!isEventVisible(event, visibility)) {
    // Do not leak existence or record any edge/node for invisible branches.
    state.seenEventIds.add(event.eventId);
    return false;
  }
  state.seenEventIds.add(event.eventId);

  switch (event.kind) {
    case 'task.created':
    case 'task.updated': {
      if (!event.taskId) return false;
      upsertNode(state, {
        id: event.taskId,
        kind: 'task',
        label: event.label ?? event.taskId,
        sublabel: event.sublabel ?? '',
        status: event.status ?? 'running',
        taskId: event.taskId,
        startedAt: event.kind === 'task.created' ? event.occurredAt : null,
        completedAt:
          event.status === 'done' || event.status === 'failed'
            ? event.occurredAt
            : null,
        sourceRefType: 'task',
        sourceRefId: event.taskId,
      });
      return true;
    }
    case 'session.started':
    case 'session.updated':
    case 'session.delegated': {
      if (!event.sessionId) return false;
      const parentId = event.parentSessionId ?? event.taskId ?? null;
      const status: NodeStatus =
        event.status ??
        (event.kind === 'session.started' || event.kind === 'session.delegated'
          ? 'running'
          : 'idle');
      upsertNode(state, {
        id: event.sessionId,
        parentId,
        kind: 'session',
        label: event.label ?? event.sessionId,
        sublabel: event.sublabel ?? '',
        status,
        sessionId: event.sessionId,
        taskId: event.taskId ?? null,
        startedAt:
          event.kind === 'session.started' || event.kind === 'session.delegated'
            ? event.occurredAt
            : null,
        completedAt:
          status === 'done' || status === 'failed' || status === 'cancelled'
            ? event.occurredAt
            : null,
        sourceRefType: 'agent-session',
        sourceRefId: event.sessionId,
      });
      return true;
    }
    case 'tool.started':
    case 'tool.finished': {
      if (!event.callId || !event.sessionId) return false;
      const parentId = event.parentRunId ?? event.sessionId;
      const status: NodeStatus =
        event.status ?? (event.kind === 'tool.finished' ? 'done' : 'running');
      upsertNode(state, {
        id: event.callId,
        parentId,
        kind: 'tool',
        label: event.label ?? event.callId,
        sublabel: event.sublabel ?? '',
        status,
        sessionId: event.sessionId,
        taskId: event.taskId ?? null,
        startedAt: event.kind === 'tool.started' ? event.occurredAt : null,
        completedAt: event.kind === 'tool.finished' ? event.occurredAt : null,
        sourceRefType: 'agent-session',
        sourceRefId: event.sessionId,
      });
      return true;
    }
    case 'subagent.started':
    case 'subagent.finished': {
      if (!event.runId || !event.sessionId) return false;
      const parentId = event.parentRunId ?? event.sessionId;
      const status: NodeStatus =
        event.status ??
        (event.kind === 'subagent.finished' ? 'done' : 'running');
      upsertNode(state, {
        id: event.runId,
        parentId,
        kind: 'subagent',
        label: event.label ?? event.runId,
        sublabel: event.sublabel ?? '',
        status,
        sessionId: event.sessionId,
        taskId: event.taskId ?? null,
        startedAt: event.kind === 'subagent.started' ? event.occurredAt : null,
        completedAt:
          event.kind === 'subagent.finished' ? event.occurredAt : null,
        sourceRefType: 'agent-session',
        sourceRefId: event.sessionId,
      });
      return true;
    }
  }
}

export function reduceGraphEvents(
  events: readonly GraphEvent[],
  visibility: VisibilityPolicy,
  maxNodes = MAX_GRAPH_NODES
): GraphSnapshot {
  const state = createGraphState(maxNodes);
  for (const event of events) {
    applyGraphEvent(state, event, visibility);
  }
  return snapshotGraph(state, visibility);
}

/**
 * Produces a canonical, visibility-checked snapshot. Sorting by `(kind, startedAt, id)`
 * ensures two different delivery orders of the same event set yield byte-equal snapshots.
 */
export function snapshotGraph(
  state: GraphReducerState,
  visibility?: VisibilityPolicy
): GraphSnapshot {
  const visibleNodes: GraphNode[] = [];
  for (const node of state.nodes.values()) {
    if (visibility) {
      if (node.sessionId !== null && !visibility.canViewSession(node.sessionId))
        continue;
      if (
        node.taskId !== null &&
        visibility.canViewTask !== undefined &&
        !visibility.canViewTask(node.taskId)
      ) {
        continue;
      }
    }
    visibleNodes.push({ ...node });
  }

  visibleNodes.sort((a, b) => {
    const kindDiff = KIND_ORDER[a.kind] - KIND_ORDER[b.kind];
    if (kindDiff !== 0) return kindDiff;
    const startA = a.startedAt ?? '';
    const startB = b.startedAt ?? '';
    if (startA !== startB) return startA < startB ? -1 : 1;
    return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
  });

  const visibleIds = new Set(visibleNodes.map((n) => n.id));
  const edges: GraphEdge[] = [];
  for (const node of visibleNodes) {
    if (node.parentId !== null && visibleIds.has(node.parentId)) {
      edges.push({
        id: `${node.parentId}->${node.id}`,
        from: node.parentId,
        to: node.id,
      });
    }
  }

  return {
    nodes: visibleNodes,
    edges,
    truncated: state.truncated,
  };
}
