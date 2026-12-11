import { t } from '@app/lib/i18n';
import { createMemo, For, type JSX, Show } from 'solid-js';
import { TEXT } from '../tokens';
import type { WidgetOf } from '../view';

export type ChartProps = Omit<WidgetOf<'chart'>, 'type'>;

const WIDTH = 480;
const HEIGHT = 220;
const PAD = { top: 12, right: 12, bottom: 36, left: 44 };
/** Series colours, as `currentColor` classes, in series order. */
const SERIES_CLASSES = [
  'text-accent',
  'text-ink-muted',
  'text-ink-extra-muted',
  'text-ink',
] as const;

/**
 * A bar or line chart drawn as inline SVG: no script, no remote asset. Labels
 * and series names are text nodes. The server already checked that each
 * series holds one finite number per label.
 */
export function Chart(props: ChartProps): JSX.Element {
  const values = (index: number) =>
    props.series[index]?.values.map((value) => value ?? 0) ?? [];
  const scale = createMemo(() => {
    const all = props.series.flatMap((_, index) => values(index));
    const max = Math.max(0, ...all);
    const min = Math.min(0, ...all);
    const span = max - min || 1;
    const plotHeight = HEIGHT - PAD.top - PAD.bottom;
    return {
      max,
      min,
      y: (value: number) => PAD.top + ((max - value) / span) * plotHeight,
    };
  });
  const slot = () =>
    (WIDTH - PAD.left - PAD.right) / Math.max(1, props.labels.length);
  const x = (index: number) => PAD.left + slot() * index + slot() / 2;
  const unit = () => (props.unit ? ` ${props.unit}` : '');

  return (
    <figure class="flex flex-col gap-2" data-testid="dynamic-ui-chart">
      <Show when={props.title}>
        {(title) => (
          <figcaption class={`${TEXT.primary} text-sm font-medium`}>
            {title()}
          </figcaption>
        )}
      </Show>
      <svg
        viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
        class="w-full"
        role="img"
        aria-label={t('dynamicUiWidgets.chartLabel', {
          series: props.series.map((one) => one.name).join(', '),
        })}
      >
        <line
          x1={PAD.left}
          x2={WIDTH - PAD.right}
          y1={scale().y(0)}
          y2={scale().y(0)}
          class="text-ink-extra-muted"
          stroke="currentColor"
        />
        <text
          x={PAD.left - 4}
          y={scale().y(scale().max) + 4}
          text-anchor="end"
          class="fill-current text-ink-muted text-[10px]"
        >
          {`${scale().max}${unit()}`}
        </text>
        <For each={props.series}>
          {(one, seriesIndex) => {
            const color = () =>
              SERIES_CLASSES[seriesIndex() % SERIES_CLASSES.length];
            return props.chart === 'bar' ? (
              <For each={values(seriesIndex())}>
                {(value, index) => {
                  const width = () =>
                    (slot() * 0.8) / Math.max(1, props.series.length);
                  const left = () =>
                    x(index()) - slot() * 0.4 + width() * seriesIndex();
                  const top = () => Math.min(scale().y(value), scale().y(0));
                  return (
                    <rect
                      x={left()}
                      y={top()}
                      width={Math.max(1, width() - 1)}
                      height={Math.abs(scale().y(0) - scale().y(value))}
                      class={color()}
                      fill="currentColor"
                    >
                      <title>{`${one.name}: ${value}${unit()}`}</title>
                    </rect>
                  );
                }}
              </For>
            ) : (
              <polyline
                points={values(seriesIndex())
                  .map((value, index) => `${x(index)},${scale().y(value)}`)
                  .join(' ')}
                class={color()}
                stroke="currentColor"
                stroke-width="2"
                fill="none"
              >
                <title>{one.name}</title>
              </polyline>
            );
          }}
        </For>
        <For each={props.labels}>
          {(label, index) => (
            <text
              x={x(index())}
              y={HEIGHT - PAD.bottom + 14}
              text-anchor="middle"
              class="fill-current text-ink-muted text-[10px]"
            >
              {label}
            </text>
          )}
        </For>
      </svg>
      <Show when={props.series.length > 1}>
        <ul class="flex flex-wrap gap-3 text-xs">
          <For each={props.series}>
            {(one, index) => (
              <li class="flex items-center gap-1">
                <span
                  class={`${SERIES_CLASSES[index() % SERIES_CLASSES.length]} inline-block size-2 rounded-full bg-current`}
                />
                <span class={TEXT.secondary}>{one.name}</span>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </figure>
  );
}
