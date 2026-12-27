import { t } from '@app/lib/i18n';
import { Button, cn } from '@ui';
import { type JSX, Show } from 'solid-js';

/** Why there is nothing to show here, and what to do about it. */
export function FeedNotice(props: {
  title: string;
  hint?: string;
  onRetry?: () => void;
  /** Tight spacing for the home widget and the side panel. */
  compact?: boolean;
  children?: JSX.Element;
}) {
  return (
    <div
      class={cn(
        'flex flex-col items-center gap-1 px-4 text-center',
        props.compact ? 'py-4' : 'py-12'
      )}
      role={props.onRetry ? 'alert' : 'status'}
    >
      <p class="text-[13px] text-ink">{props.title}</p>
      <Show when={props.hint}>
        <p class="max-w-md text-xs text-ink-muted">{props.hint}</p>
      </Show>
      <Show when={props.onRetry || props.children}>
        <div class="mt-2 flex flex-wrap justify-center gap-2">
          <Show when={props.onRetry}>
            {(retry) => (
              <Button variant="secondary" size="sm" onClick={() => retry()()}>
                {t('feed.retry')}
              </Button>
            )}
          </Show>
          {props.children}
        </div>
      </Show>
    </div>
  );
}
