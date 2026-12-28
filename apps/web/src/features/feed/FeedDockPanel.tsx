import { t } from '@app/lib/i18n';
import CloseIcon from '@icon/system/regular/x.svg';
import { Button } from '@ui';
import { Show } from 'solid-js';
import { FeedScreen } from './views/feed-screen';

/** The feed beside another screen, with the same tab, posts and drafts. */
export function FeedDockPanel(props: { onClose?: () => void }) {
  return (
    <section
      aria-label={t('feed.title')}
      class="flex h-full min-h-0 flex-col bg-panel text-ink"
    >
      <header class="flex items-center justify-between gap-2 px-3 pt-2">
        <h2 class="text-[13px] font-light text-ink">{t('feed.title')}</h2>
        <Show when={props.onClose}>
          {(close) => (
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={t('feed.closePanel')}
              tooltip={t('feed.closePanel')}
              onClick={() => close()()}
            >
              <CloseIcon class="size-4" aria-hidden="true" />
            </Button>
          )}
        </Show>
      </header>
      <FeedScreen surface="panel" />
    </section>
  );
}
