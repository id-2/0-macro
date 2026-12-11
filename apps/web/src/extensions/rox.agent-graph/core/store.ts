// Per-activation live graph store & preference storage for `rox.agent-graph`.
//
// Graph nodes live in memory only for the duration of an activation and are
// discarded on deactivate. View preferences live in `host.storage` under
// `prefs/view` so they survive disable/re-enable and are cleared by `deletePackageData`.

import type { Host, ObjectRef } from '@macro-inc/extension-sdk';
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

export interface ViewPreferences {
  readonly colorBy: 'type' | 'status';
  readonly activeOnly: boolean;
  readonly collapsedIds: readonly string[];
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

/** Clears all package-owned preference keys on explicit `delete-data`. */
export async function deletePackageData(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'prefs/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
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
