import { t } from '@app/lib/i18n';
import { Button, ToggleSwitch } from '@ui';
import { Show } from 'solid-js';

/**
 * The bar under a routine that isn't created yet, in view wherever the page
 * is scrolled: that it is a draft, whether it will be on, Cancel and Create.
 */
export function DraftBar(props: {
  enabled: boolean;
  pending: boolean;
  /** The template it came from still needs values. */
  incomplete: boolean;
  onEnabled(enabled: boolean): void;
  onCancel(): void;
  onCreate(): void;
}) {
  return (
    <div
      role="group"
      aria-label={t('routinesUi.draftBar')}
      class="mx-auto flex w-full max-w-[760px] flex-wrap items-center gap-x-4 gap-y-2 px-10 py-3 @max-[600px]/routine:px-4"
    >
      <div role="status" class="grid min-w-40 flex-1 text-sm">
        <span class="font-medium text-ink">{t('routinesUi.draftStatus')}</span>
        <span class="text-xs text-ink-muted">
          <Show
            when={!props.incomplete}
            fallback={t('routinesUi.draftMissing')}
          >
            {props.enabled
              ? t('routinesUi.draftWillBeOn')
              : t('routinesUi.draftWillBeOff')}
          </Show>
        </span>
      </div>
      <ToggleSwitch
        label={t('routinesUi.turnOnAtOnce')}
        labelClass="text-sm text-ink"
        checked={props.enabled}
        disabled={props.pending}
        onChange={(enabled) => props.onEnabled(enabled)}
      />
      <div class="ml-auto flex items-center gap-2">
        <Button
          variant="ghost"
          disabled={props.pending}
          onClick={() => props.onCancel()}
        >
          {t('routinesUi.cancel')}
        </Button>
        <Button
          variant="primary"
          disabled={props.pending || props.incomplete}
          onClick={() => props.onCreate()}
        >
          {props.pending
            ? t('routinesUi.creating')
            : t('routinesUi.createRoutine')}
        </Button>
      </div>
    </div>
  );
}
