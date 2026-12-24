import { Card } from '@ui';
import { For, type JSX } from 'solid-js';
import type { Widget, WidgetOf } from '../view';

export type DetailsProps = Omit<WidgetOf<'details'>, 'type'> & {
  renderChild?: (node: Widget) => JSX.Element;
};

export function Details(props: DetailsProps) {
  return (
    <Card variant="outlined" data-testid="dynamic-ui-details">
      <details open={props.open ?? false} class="group min-w-0">
        <summary class="text-ink list-none px-3 py-2 text-sm font-medium select-none">
          <span class="inline-flex items-center gap-2">
            <span class="text-ink-muted text-xs transition-transform group-open:rotate-90">
              ▸
            </span>
            <span>{props.summary}</span>
          </span>
        </summary>
        <div class="flex min-w-0 flex-col gap-2 border-t border-edge-muted px-3 py-2.5">
          <For each={props.children}>
            {(child) => props.renderChild?.(child) ?? null}
          </For>
        </div>
      </details>
    </Card>
  );
}
