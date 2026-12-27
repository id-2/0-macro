import { t } from '@app/lib/i18n';
import { Button } from '@ui';
import { Show } from 'solid-js';

/** In place of the message field in a session of somebody else's personal bot. */
export function OwnerOnlyNotice(props: {
  owner: string;
  /** Present while the bot works. */
  onStop?: () => void;
}) {
  return (
    <section
      aria-label={t('common.agentOwnerOnlyLabel')}
      class="flex min-w-0 flex-wrap items-center gap-3 rounded-2xl border border-edge bg-surface px-4 py-3"
    >
      <p class="min-w-0 flex-1 basis-56 text-sm break-words text-ink-muted">
        {t('common.agentOwnerOnly', { owner: props.owner })}
      </p>
      <Show when={props.onStop}>
        {(stop) => (
          <Button size="sm" variant="secondary" onClick={() => stop()()}>
            {t('common.agentStop')}
          </Button>
        )}
      </Show>
    </section>
  );
}
