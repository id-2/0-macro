// Per-activation listener registry for `rox.agent.session-resume`. Cleared on deactivate.

type Listener = () => void;

let open = false;
const listeners = new Set<Listener>();

export function openRefresh(): void {
  open = true;
}

export function closeRefresh(): void {
  open = false;
  listeners.clear();
}

export function subscribeRefresh(fn: Listener): () => void {
  if (!open) return () => {};
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
}

export function publishRefresh(): number {
  for (const fn of listeners) fn();
  return listeners.size;
}

export function refreshSubscribers(): number {
  return listeners.size;
}
