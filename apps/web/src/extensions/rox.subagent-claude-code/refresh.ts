// Per-activation listener registry for `rox.subagent-claude-code`. Cleared on deactivate.

type Listener = () => void;

let open = false;
const listeners = new Map<string, Set<Listener>>();

export function openRefresh(): void {
  open = true;
}

export function closeRefresh(): void {
  open = false;
  listeners.clear();
}

export function subscribeRefresh(sessionId: string, fn: Listener): () => void {
  if (!open) return () => {};
  let set = listeners.get(sessionId);
  if (!set) {
    set = new Set();
    listeners.set(sessionId, set);
  }
  set.add(fn);
  return () => {
    set.delete(fn);
    if (set.size === 0) listeners.delete(sessionId);
  };
}

export function publishRefresh(sessionId: string): number {
  const set = listeners.get(sessionId);
  if (!set) return 0;
  for (const fn of set) fn();
  return set.size;
}

export function refreshSubscribers(): number {
  let total = 0;
  for (const set of listeners.values()) total += set.size;
  return total;
}
