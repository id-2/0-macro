import { Card, cn } from '@ui';
import { Show } from 'solid-js';
import { useViewState } from '../state';
import type { WidgetOf } from '../view';
import { formatStateValue, toneTextClass } from './helpers';

export type MetricProps = Omit<WidgetOf<'metric'>, 'type'>;

export function Metric(props: MetricProps) {
  const viewState = useViewState();
  const displayValue = () => {
    if (props.bind && viewState) {
      const bound = formatStateValue(viewState.get(props.bind));
      if (bound !== undefined) return bound;
    }
    return props.value;
  };

  return (
    <Card variant="outlined" class="p-3" data-testid="dynamic-ui-metric">
      <div class="flex min-w-0 flex-col gap-1">
        <span class="text-ink-muted truncate text-xs font-medium">
          {props.label}
        </span>
        <div class="flex min-w-0 flex-wrap items-baseline gap-2">
          <span class="text-ink text-xl font-semibold tabular-nums">
            {displayValue()}
          </span>
          <Show when={props.delta}>
            {(delta) => (
              <span
                class={cn(
                  'text-xs font-medium tabular-nums',
                  toneTextClass(props.tone)
                )}
              >
                {delta()}
              </span>
            )}
          </Show>
        </div>
        <Show when={props.note}>
          {(note) => <span class="text-ink-extra-muted text-xs">{note()}</span>}
        </Show>
      </div>
    </Card>
  );
}
