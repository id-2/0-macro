import { Card, cn, ProgressPill } from '@ui';
import { Show } from 'solid-js';
import { useViewState } from '../state';
import type { WidgetOf } from '../view';
import { finiteNumber, toneBarClass } from './helpers';

export type ProgressProps = Omit<WidgetOf<'progress'>, 'type'>;

export function Progress(props: ProgressProps) {
  const viewState = useViewState();
  const max = () => Math.max(1e-9, finiteNumber(props.max, 100));
  const value = () => {
    if (props.bind && viewState) {
      const bound = viewState.getNumber(props.bind);
      if (bound !== undefined) return bound;
    }
    return finiteNumber(props.value, 0);
  };
  const clamped = () => Math.max(0, Math.min(max(), value()));
  const percent = () => Math.round((clamped() / max()) * 100);

  return (
    <Card variant="outlined" class="p-3" data-testid="dynamic-ui-progress">
      <div class="flex flex-col gap-2">
        <div class="flex items-center justify-between gap-2">
          <Show when={props.label}>
            {(text) => (
              <span class="text-ink min-w-0 truncate text-xs font-medium">
                {text()}
              </span>
            )}
          </Show>
          <ProgressPill
            value={clamped()}
            max={max()}
            label={
              props.label ? `${props.label}: ${percent()}%` : `${percent()}%`
            }
          />
        </div>
        <div
          class="h-2 w-full overflow-hidden rounded-full bg-ink/10"
          aria-hidden="true"
        >
          <div
            class={cn('h-full rounded-full', toneBarClass(props.tone))}
            style={{ width: `${percent()}%` }}
          />
        </div>
      </div>
    </Card>
  );
}
