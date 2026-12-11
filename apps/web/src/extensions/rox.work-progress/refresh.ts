// Refresh hub of one activation. `activate` opens it, `deactivate` closes it
// and drops every subscriber, so a disabled package keeps no listener. The
// web event handler `onSessionUpdated` publishes into it; open panels refetch.

type Listener = (sessionId: string) => void;

let listeners: Set<Listener> | undefined;

/** Opens the hub for a new activation. */
export function openRefresh(): void {
  listeners = new Set();
}

/** Closes the hub; returns how many subscribers were dropped. */
export function closeRefresh(): number {
  const dropped = listeners?.size ?? 0;
  listeners?.clear();
  listeners = undefined;
  return dropped;
}

/** Subscribes while the hub is open; returns the unsubscribe. */
export function subscribeRefresh(listener: Listener): () => void {
  const current = listeners;
  current?.add(listener);
  return () => {
    current?.delete(listener);
  };
}

/** Notifies subscribers; does nothing while closed. */
export function publishRefresh(sessionId: string): number {
  for (const listener of listeners ?? []) listener(sessionId);
  return listeners?.size ?? 0;
}

/** Subscriber count, for tests. */
export function refreshSubscribers(): number {
  return listeners?.size ?? 0;
}
