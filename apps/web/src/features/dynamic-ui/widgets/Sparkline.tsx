import { t } from '@app/lib/i18n';
import { Card, cn } from '@ui';
import { createMemo, Show } from 'solid-js';
import type { WidgetOf } from '../view';
import { finiteNumber, toneStrokeClass } from './helpers';

export type SparklineProps = Omit<WidgetOf<'sparkline'>, 'type'>;

const WIDTH = 180;
const HEIGHT = 40;
const PAD = 3;

export function Sparkline(props: SparklineProps) {
  const numericValues = createMemo(() =>
    props.values.map((value) => finiteNumber(value, 0))
  );
  const stats = createMemo(() => {
    const vals = numericValues();
    if (vals.length === 0) return { min: 0, max: 0, last: 0, points: '' };
    const min = Math.min(...vals);
    const max = Math.max(...vals);
    const span = max - min || 1;
    const stepX = vals.length > 1 ? (WIDTH - PAD * 2) / (vals.length - 1) : 0;
    const points = vals
      .map((value, index) => {
        const x = PAD + index * stepX;
        const y = HEIGHT - PAD - ((value - min) / span) * (HEIGHT - PAD * 2);
        return `${x.toFixed(1)},${y.toFixed(1)}`;
      })
      .join(' ');
    return { min, max, last: vals[vals.length - 1] ?? 0, points };
  });

  const format = (value: number) =>
    props.unit ? `${value} ${props.unit}` : String(value);

  return (
    <Card variant="outlined" class="p-3" data-testid="dynamic-ui-sparkline">
      <div class="flex items-center justify-between gap-3">
        <div class="flex min-w-0 flex-col gap-0.5">
          <Show when={props.label}>
            {(label) => (
              <span class="text-ink-muted truncate text-xs font-medium">
                {label()}
              </span>
            )}
          </Show>
          <span class="text-ink text-sm font-semibold tabular-nums">
            {format(stats().last)}
          </span>
          <span class="text-ink-extra-muted text-xxs tabular-nums">
            {format(stats().min)} to {format(stats().max)}
          </span>
        </div>
        <svg
          viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
          role="img"
          aria-label={props.label ?? t('agentInteractions.sparkline')}
          class="h-10 w-36 shrink-0"
        >
          <polyline
            fill="none"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
            points={stats().points}
            class={cn(toneStrokeClass(props.tone))}
          />
        </svg>
      </div>
    </Card>
  );
}
