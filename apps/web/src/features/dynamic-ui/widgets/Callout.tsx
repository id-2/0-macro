import { Card, cn } from '@ui';
import { Show } from 'solid-js';
import type { WidgetOf } from '../view';
import { toneSurfaceClass, toneTextClass } from './helpers';

export type CalloutProps = Omit<WidgetOf<'callout'>, 'type'>;

export function Callout(props: CalloutProps) {
  return (
    <Card
      variant="outlined"
      role="note"
      class={cn('p-3', toneSurfaceClass(props.tone))}
      data-testid="dynamic-ui-callout"
    >
      <div class="flex min-w-0 flex-col gap-1">
        <Show when={props.title}>
          {(title) => (
            <span
              class={cn('text-sm font-semibold', toneTextClass(props.tone))}
            >
              {title()}
            </span>
          )}
        </Show>
        <p class="text-ink text-sm leading-5 whitespace-pre-wrap">
          {props.body}
        </p>
      </div>
    </Card>
  );
}
