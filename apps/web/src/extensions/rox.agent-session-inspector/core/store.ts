// Per-activation UI state hub for `rox.agent-session-inspector`.
//
// Invariant: NO copy of any session log is ever persisted in package storage.
// Only lightweight UI preferences (selected view, last filter) are stored under
// `prefs/inspector` and removed on explicit `deletePackageData`.

import type { Host } from '@macro-inc/extension-sdk';
import type { RawSessionEvent } from './model';

export const INSPECTOR_PREFS_KEY = 'prefs/inspector';

export interface InspectorPreferences {
  readonly view: 'events' | 'statistics';
  readonly typeFilter: string;
}

export const DEFAULT_INSPECTOR_PREFS: InspectorPreferences = {
  view: 'events',
  typeFilter: '',
};

type RefreshListener = (sessionId: string) => void;

let listeners: Set<RefreshListener> | undefined;
const ephemeralLogs = new Map<string, readonly RawSessionEvent[]>();

export function openInspectorHub(): void {
  listeners = new Set<RefreshListener>();
}

export function closeInspectorHub(): void {
  listeners?.clear();
  listeners = undefined;
  ephemeralLogs.clear();
}

export function inspectorListenerCount(): number {
  return listeners?.size ?? 0;
}

export function subscribeInspectorRefresh(
  listener: RefreshListener
): () => void {
  if (!listeners) return () => {};
  listeners.add(listener);
  return () => {
    listeners?.delete(listener);
  };
}

export function notifyInspectorRefresh(sessionId: string): number {
  if (!listeners) return 0;
  for (const listener of listeners) listener(sessionId);
  return listeners.size;
}

/** Registers in-memory projected events for the current activation (never persisted). */
export function setEphemeralSessionLog(
  sessionId: string,
  events: readonly RawSessionEvent[]
): void {
  ephemeralLogs.set(sessionId, events);
}

export function getEphemeralSessionLog(
  sessionId: string
): readonly RawSessionEvent[] {
  return ephemeralLogs.get(sessionId) ?? [];
}

export async function loadInspectorPreferences(
  host: Host
): Promise<InspectorPreferences> {
  const defaultView =
    host.settings.get<string>('default-view') === 'statistics'
      ? 'statistics'
      : 'events';
  const stored =
    await host.storage.get<Partial<InspectorPreferences>>(INSPECTOR_PREFS_KEY);
  if (!stored?.value) {
    return { view: defaultView, typeFilter: '' };
  }
  return {
    view: stored.value.view === 'statistics' ? 'statistics' : 'events',
    typeFilter:
      typeof stored.value.typeFilter === 'string'
        ? stored.value.typeFilter
        : '',
  };
}

export async function saveInspectorPreferences(
  host: Host,
  prefs: InspectorPreferences
): Promise<void> {
  await host.storage.set(INSPECTOR_PREFS_KEY, prefs);
}

/** Removes all package-owned UI preferences on explicit `delete-data`. */
export async function deletePackageData(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'prefs/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}
