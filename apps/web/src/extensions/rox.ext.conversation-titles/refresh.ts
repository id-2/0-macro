// Per-activation refresh hub for `rox.ext.conversation-titles` (D20).
// Emptied completely on `deactivate()`.

type Listener = (sessionId: string) => void;

const listeners = new Set<Listener>();
let active = false;

export function openRefresh(): void {
  active = true;
}

export function closeRefresh(): void {
  active = false;
  listeners.clear();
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

export function activeListenerCount(): number {
  return listeners.size;
}
