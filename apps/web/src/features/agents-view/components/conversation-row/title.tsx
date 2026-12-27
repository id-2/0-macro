import { cn } from '@ui';
import { type JSX, Show } from 'solid-js';
import { useConversationRow } from './context';

/** The row's two lines: its title and age, then what tells it from the rest. */
export function ConversationRowTitle(props: {
  age: string;
  /** The model, or the agent while the model is unknown. */
  detail?: string;
  /** Marks beside the title, such as a routine's. */
  children?: JSX.Element;
}) {
  const row = useConversationRow();
  return (
    <span class="pointer-events-none relative flex min-w-0 flex-1 flex-col">
      <span class="flex min-w-0 items-center gap-1.5">
        <span
          class={cn(
            'min-w-0 flex-1 truncate text-sm leading-5 font-normal text-ink',
            row.unread && 'font-medium',
            row.untitled && 'text-ink-extra-muted'
          )}
        >
          {row.title}
        </span>
        {props.children}
        <span class="shrink-0 text-xs text-ink-muted tabular-nums">
          {props.age}
        </span>
      </span>
      <span class="flex min-w-0 items-center gap-1 text-xs leading-4 text-ink-muted">
        <Show when={row.statusLabel}>
          <span
            class={cn(
              'max-w-full shrink-0 truncate',
              row.failed && 'text-failure-ink',
              row.state === 'waiting' && 'text-warning-ink'
            )}
          >
            {row.statusLabel}
          </span>
        </Show>
        <Show when={row.statusLabel && props.detail}>
          <span aria-hidden="true">·</span>
        </Show>
        <span class="min-w-0 truncate">{props.detail}</span>
      </span>
    </span>
  );
}
