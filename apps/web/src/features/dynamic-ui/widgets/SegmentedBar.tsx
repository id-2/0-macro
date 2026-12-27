import { Card, cn } from '@ui';
import { createMemo, For, Show } from 'solid-js';
import type { WidgetOf } from '../view';
import { finiteNumber, toneBarClass } from './helpers';

export type SegmentedBarProps = Omit<WidgetOf<'segmentedBar'>, 'type'>;

export function SegmentedBar(props: SegmentedBarProps) {
  const normalized = createMemo(() =>
    props.parts.map((part) => ({
      ...part,
      numeric: Math.max(0, finiteNumber(part.value, 0)),
    }))
  );
  const total = createMemo(() =>
    normalized().reduce((sum, part) => sum + part.numeric, 0)
  );
  const ariaSummary = () =>
    normalized()
      .map((part) =>
        props.unit
          ? `${part.label}: ${part.numeric} ${props.unit}`
          : `${part.label}: ${part.numeric}`
      )
      .join(', ');

  return (
    <Card variant="outlined" class="p-3" data-testid="dynamic-ui-segmented-bar">
      <div class="flex flex-col gap-2">
        <Show when={props.title}>
          {(title) => <h3 class="text-ink text-sm font-semibold">{title()}</h3>}
        </Show>
        <div
          role="img"
          aria-label={ariaSummary()}
          class="flex h-3 w-full overflow-hidden rounded-full bg-ink/10"
        >
          <For each={normalized()}>
            {(part) => {
              const share = () =>
                total() > 0 ? (part.numeric / total()) * 100 : 0;
              return (
                <Show when={share() > 0}>
                  <div
                    class={cn('h-full', toneBarClass(part.tone))}
                    style={{ width: `${share()}%` }}
                  />
                </Show>
              );
            }}
          </For>
        </div>
        <ul class="flex flex-wrap gap-x-3 gap-y-1 text-xs">
          <For each={normalized()}>
            {(part) => (
              <li class="inline-flex items-center gap-1.5">
                <span
                  aria-hidden="true"
                  class={cn('size-2 rounded-full', toneBarClass(part.tone))}
                />
                <span class="text-ink-muted">{part.label}</span>
                <span class="text-ink font-medium tabular-nums">
                  {part.numeric}
                  {props.unit ? ` ${props.unit}` : ''}
                </span>
              </li>
            )}
          </For>
        </ul>
      </div>
    </Card>
  );
}
