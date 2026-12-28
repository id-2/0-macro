import { t } from '@app/lib/i18n';
import { Card, cn } from '@ui';
import { Show } from 'solid-js';
import { useViewState } from '../state';
import type { WidgetOf } from '../view';
import { finiteNumber, toneStrokeClass } from './helpers';

export type GaugeProps = Omit<WidgetOf<'gauge'>, 'type'>;

const GAUGE_RADIUS = 28;
const GAUGE_CIRCUMFERENCE = 2 * Math.PI * GAUGE_RADIUS;

export function Gauge(props: GaugeProps) {
  const viewState = useViewState();
  const min = () => finiteNumber(props.min, 0);
  const max = () => {
    const hi = finiteNumber(props.max, 100);
    return hi > min() ? hi : min() + 1;
  };
  const value = () => {
    if (props.bind && viewState) {
      const bound = viewState.getNumber(props.bind);
      if (bound !== undefined) return bound;
    }
    return finiteNumber(props.value, min());
  };
  const ratio = () =>
    Math.max(0, Math.min(1, (value() - min()) / (max() - min())));
  const formatted = () =>
    props.unit ? `${value()} ${props.unit}` : String(value());

  return (
    <Card variant="outlined" class="p-3" data-testid="dynamic-ui-gauge">
      <div
        class="flex items-center gap-3"
        role="meter"
        aria-label={props.label ?? t('agentInteractions.gauge')}
        aria-valuemin={min()}
        aria-valuemax={max()}
        aria-valuenow={value()}
      >
        <svg viewBox="0 0 72 72" class="size-16 shrink-0" aria-hidden="true">
          <circle
            cx="36"
            cy="36"
            r={GAUGE_RADIUS}
            fill="none"
            stroke-width="6"
            class="stroke-ink/15"
          />
          <circle
            cx="36"
            cy="36"
            r={GAUGE_RADIUS}
            fill="none"
            stroke-width="6"
            stroke-linecap="round"
            stroke-dasharray={String(GAUGE_CIRCUMFERENCE)}
            stroke-dashoffset={GAUGE_CIRCUMFERENCE * (1 - ratio())}
            transform="rotate(-90 36 36)"
            class={cn(toneStrokeClass(props.tone))}
          />
        </svg>
        <div class="flex min-w-0 flex-col gap-0.5">
          <span class="text-ink text-lg font-semibold tabular-nums">
            {formatted()}
          </span>
          <Show when={props.label}>
            {(label) => (
              <span class="text-ink-muted truncate text-xs">{label()}</span>
            )}
          </Show>
          <span class="text-ink-extra-muted text-xxs tabular-nums">
            {min()} to {max()}
          </span>
        </div>
      </div>
    </Card>
  );
}
