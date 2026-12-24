import { Card } from '@ui';
import { For, Show } from 'solid-js';
import type { WidgetOf } from '../view';

export type KeyValueProps = Omit<WidgetOf<'keyValue'>, 'type'>;

export function KeyValue(props: KeyValueProps) {
  return (
    <Card variant="outlined" class="p-3" data-testid="dynamic-ui-key-value">
      <div class="flex flex-col gap-2">
        <Show when={props.title}>
          {(title) => <h3 class="text-ink text-sm font-semibold">{title()}</h3>}
        </Show>
        <dl class="grid grid-cols-[minmax(6rem,auto)_1fr] gap-x-4 gap-y-1.5 text-xs">
          <For each={props.entries}>
            {(entry) => (
              <>
                <dt class="text-ink-muted font-medium">{entry.key}</dt>
                <dd class="text-ink min-w-0 break-words">{entry.value}</dd>
              </>
            )}
          </For>
        </dl>
      </div>
    </Card>
  );
}
