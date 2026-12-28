import { onCleanup } from 'solid-js';
import { validate as isUuid } from 'uuid';

type Resolve = (action: 'waiting' | 'failed') => string | undefined;
let resolve: Resolve | undefined;

export function bindActivityTargets(current: Resolve) {
  resolve = current;
  onCleanup(() => {
    if (resolve === current) resolve = undefined;
  });
}

// The widget specifies only an action. On cold launch, account change or
// resolution, go to the list. Never accept an id or a route from the widget.
export function activityDestination(query: string) {
  if (query !== 'activity=waiting' && query !== 'activity=failed') return;
  const id = resolve?.(query === 'activity=waiting' ? 'waiting' : 'failed');
  return id && isUuid(id) ? `/agents/${id}` : '/agents';
}
