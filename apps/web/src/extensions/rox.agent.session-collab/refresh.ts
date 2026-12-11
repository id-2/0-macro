// Per-activation refresh hub and live viewer stream registry for `rox.agent.session-collab`.
// Cleared completely on `deactivate()`.

type Listener = (sessionId: string) => void;

const listeners = new Set<Listener>();
const viewerStreams = new Map<string, Set<string>>();
let active = false;

export function openRefresh(): void {
  active = true;
}

export function closeRefresh(): void {
  active = false;
  listeners.clear();
  viewerStreams.clear();
}

export function subscribeRefresh(listener: Listener): () => void {
  if (!active) return () => {};
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function publishRefresh(sessionId: string): number {
  if (!active) return 0;
  for (const listener of listeners) listener(sessionId);
  return listeners.size;
}

export function registerViewerStream(sessionId: string, userId: string): void {
  if (!active) return;
  let set = viewerStreams.get(sessionId);
  if (!set) {
    set = new Set();
    viewerStreams.set(sessionId, set);
  }
  set.add(userId);
}

export function closeViewerStream(sessionId: string, userId: string): boolean {
  const set = viewerStreams.get(sessionId);
  if (!set) return false;
  return set.delete(userId);
}

export function hasActiveViewerStream(
  sessionId: string,
  userId: string
): boolean {
  return active && (viewerStreams.get(sessionId)?.has(userId) ?? false);
}

export function activeListenerCount(): number {
  return listeners.size;
}
