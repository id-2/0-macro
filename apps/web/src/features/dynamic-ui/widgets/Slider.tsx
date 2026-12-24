import { Slider as UiSlider } from '@ui';
import { Show } from 'solid-js';
import { useViewState } from '../state';
import type { WidgetOf } from '../view';
import { finiteNumber } from './helpers';

export type SliderWidgetProps = Omit<WidgetOf<'slider'>, 'type'>;

export function SliderWidget(props: SliderWidgetProps) {
  const viewState = useViewState();
  const min = () => finiteNumber(props.min, 0);
  const max = () => {
    const hi = finiteNumber(props.max, 100);
    return hi > min() ? hi : min() + 1;
  };
  const step = () => {
    const raw = finiteNumber(props.step, 1);
    return raw > 0 ? raw : 1;
  };
  const value = () => {
    const bound = viewState?.getNumber(props.bind);
    const current = bound ?? min();
    return Math.max(min(), Math.min(max(), current));
  };

  return (
    <div class="flex min-w-0 flex-col gap-1" data-testid="dynamic-ui-slider">
      <UiSlider
        minValue={min()}
        maxValue={max()}
        step={step()}
        value={[value()]}
        aria-label={props.label ?? props.bind}
        onChange={(values) => {
          const next = values[0];
          if (typeof next === 'number' && Number.isFinite(next)) {
            viewState?.set(props.bind, next);
          }
        }}
      >
        <div class="flex items-center justify-between gap-2 text-xs">
          <Show when={props.label}>
            {(label) => (
              <UiSlider.Label class="text-ink-muted font-medium">
                {label()}
              </UiSlider.Label>
            )}
          </Show>
          <span class="text-ink tabular-nums">
            {value()}
            {props.unit ? ` ${props.unit}` : ''}
          </span>
        </div>
        <UiSlider.Track>
          <UiSlider.Fill />
          <UiSlider.Thumb aria-label={props.label ?? props.bind}>
            <UiSlider.Input />
          </UiSlider.Thumb>
        </UiSlider.Track>
      </UiSlider>
    </div>
  );
}
