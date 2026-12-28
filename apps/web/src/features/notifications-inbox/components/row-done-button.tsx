import { t } from '@app/lib/i18n';
import { TOKENS } from '@core/hotkey/tokens';
import CheckIcon from '@icon/system/regular/check.svg';
import { Button, cn } from '@ui';

/**
 * A row's time and its Mark done. With a pointer or the keyboard, the button
 * takes the time's place on the highlighted or hovered row, so nothing moves.
 * Touch has neither, so there it stays beside the time; a swipe does the same.
 */
export function RowDoneButton(props: {
  time: string;
  highlighted: boolean;
  onDone: () => void;
}) {
  return (
    <span class="relative flex shrink-0 items-center gap-1">
      <span
        class={cn(
          'block not-touch:group-hover/done-row:invisible',
          props.highlighted && 'not-touch:invisible'
        )}
      >
        {props.time}
      </span>
      <span
        class={cn(
          'not-touch:absolute not-touch:top-1/2 not-touch:-right-1.5 not-touch:-translate-y-1/2',
          'touch:-my-3 touch:-mr-2',
          !props.highlighted &&
            'not-touch:invisible not-touch:group-hover/done-row:visible'
        )}
      >
        <Button
          size="icon-sm"
          variant="ghost"
          class="touch:size-11 touch:text-ink-extra-muted"
          aria-label={t('notificationsInbox.markDone')}
          tooltip={{
            content: t('notificationsInbox.markDone'),
            hotkey: TOKENS.entity.action.markDone,
          }}
          onClick={(event) => {
            event.stopPropagation();
            props.onDone();
          }}
        >
          <CheckIcon class="size-4" />
        </Button>
      </span>
    </span>
  );
}
