// Per-activation state & refresh hub for `rox.side-chat` (D03).
// Cleared completely on `deactivate()` so the side pane closes and 0 listeners remain.

export interface ActiveSidePane {
  readonly sourceId: string;
  readonly childId: string;
  readonly branchMessageId: string;
  readonly title: string;
  readonly upToTurn?: number;
  readonly copiedTurns?: number;
}

type Listener = (sourceId: string) => void;

const listeners = new Set<Listener>();
let activePane: ActiveSidePane | undefined;
let active = false;

export function openRefresh(): void {
  active = true;
}

export function closeRefresh(): void {
  active = false;
  activePane = undefined;
  listeners.clear();
}

export function getActiveSidePane(): ActiveSidePane | undefined {
  return active ? activePane : undefined;
}

export function setActiveSidePane(pane: ActiveSidePane | undefined): void {
  if (!active) return;
  activePane = pane;
  if (pane) publishRefresh(pane.sourceId);
}

export function subscribeRefresh(listener: Listener): () => void {
  if (!active) return () => {};
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function publishRefresh(sourceId: string): number {
  if (!active) return 0;
  for (const listener of listeners) listener(sourceId);
  return listeners.size;
}

export function activeListenerCount(): number {
  return listeners.size;
}
