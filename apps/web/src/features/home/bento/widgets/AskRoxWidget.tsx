import { t } from '@app/lib/i18n';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { Button } from '@ui';
import { getNormalizedKeyString } from '@ui/components/Hotkey';
import { Show } from 'solid-js';
import { HomeWidgetFrame } from '../HomeWidgetFrame';

const SEND_SHORTCUT = 'cmd+enter';

/** The composer that starts a chat with Rox. The draft belongs to its owner. */
export function AskRoxWidget(props: {
  draft: string;
  onDraftChange: (draft: string) => void;
  onSubmit: (prompt: string) => void;
}) {
  const submit = (event: Event) => {
    event.preventDefault();
    const prompt = props.draft.trim();
    if (prompt) props.onSubmit(prompt);
  };

  return (
    <HomeWidgetFrame id="ask-rox">
      <form class="flex min-h-0 flex-1 flex-col gap-2" onSubmit={submit}>
        <textarea
          aria-label={t('home.askLabel')}
          placeholder={t('home.askPlaceholder')}
          value={props.draft}
          onInput={(event) => props.onDraftChange(event.currentTarget.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && (event.metaKey || event.ctrlKey))
              submit(event);
          }}
          class="min-h-24 flex-1 resize-none rounded-xl border border-edge-muted bg-input px-3 py-2 text-sm leading-normal text-ink placeholder:text-ink-placeholder outline-none focus-visible:border-edge-focus touch:text-base"
        />
        <div class="flex flex-wrap items-center justify-end gap-3">
          <Show when={!isTouchDevice()}>
            <span class="text-xs text-ink-muted">
              {t('home.askKeys', {
                keys: getNormalizedKeyString({
                  shortcut: SEND_SHORTCUT,
                  showPlus: true,
                }),
              })}
            </span>
          </Show>
          <Button
            type="submit"
            variant="primary"
            size="sm"
            disabled={!props.draft.trim()}
          >
            {t('home.askSend')}
          </Button>
        </div>
      </form>
    </HomeWidgetFrame>
  );
}
