import { Show } from 'solid-js';
import type { WidgetOf } from '../view';

export type DividerProps = Omit<WidgetOf<'divider'>, 'type'>;

export function Divider(props: DividerProps) {
  return (
    <div
      role="separator"
      class="flex w-full items-center gap-2 py-1"
      data-testid="dynamic-ui-divider"
    >
      <span class="h-px flex-1 bg-edge-muted" aria-hidden="true" />
      <Show when={props.label}>
        {(label) => (
          <>
            <span class="text-ink-extra-muted shrink-0 text-xxs font-medium tracking-wide uppercase">
              {label()}
            </span>
            <span class="h-px flex-1 bg-edge-muted" aria-hidden="true" />
          </>
        )}
      </Show>
    </div>
  );
}
