// Per-activation refresh hub and suggestion cache for `rox.session-search`.
// Emptied completely on `deactivate()` so zero listeners or cached entries survive disable.

type Listener = (sessionId: string) => void;

const listeners = new Set<Listener>();
const suggestionCache = new Map<string, readonly string[]>();
let active = false;

export function openRefresh(): void {
  active = true;
}

export function closeRefresh(): void {
  active = false;
  listeners.clear();
  suggestionCache.clear();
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
  suggestionCache.clear();
  for (const listener of listeners) listener(sessionId);
  return listeners.size;
}

export function getCachedSuggestions(
  prefix: string
): readonly string[] | undefined {
  return active ? suggestionCache.get(prefix) : undefined;
}

export function setCachedSuggestions(
  prefix: string,
  items: readonly string[]
): void {
  if (!active) return;
  suggestionCache.set(prefix, items);
}

export function activeListenerCount(): number {
  return listeners.size;
}
