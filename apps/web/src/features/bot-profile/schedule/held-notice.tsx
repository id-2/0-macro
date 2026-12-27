import type { BlockReason } from '@app/features/routines/core/block-reasons';
import { t } from '@app/lib/i18n';
import WarningIcon from '@icon/system/regular/warning-circle.svg';
import { Button } from '@ui';
import { For } from 'solid-js';

/** Every reason an automation is held, each with what clears it: they are
 *  cleared one by one. */
export function HeldNotice(props: {
  name: string;
  reasons: readonly BlockReason[];
  disabled: boolean;
  onFix(reason: BlockReason): void;
}) {
  return (
    <section
      aria-label={`${t('botSchedule.held')}: ${props.name}`}
      class="grid min-w-0 gap-2 rounded-lg bg-warning-bg px-3 py-2"
    >
      <h4 class="flex items-center gap-2 text-sm font-medium text-ink">
        <WarningIcon class="size-4 shrink-0 text-warning-ink" />
        {t('botSchedule.held')}
      </h4>
      <ul class="grid min-w-0 gap-2">
        <For each={props.reasons}>
          {(reason) => (
            <li class="flex min-w-0 flex-wrap items-center justify-between gap-x-3 gap-y-1">
              <span class="min-w-0 flex-1 basis-48 text-sm text-ink">
                {t(`botSchedule.held_${reason}`)}
              </span>
              <Button
                size="sm"
                variant="secondary"
                disabled={props.disabled}
                onClick={() => props.onFix(reason)}
              >
                {t(`botSchedule.fix_${reason}`)}
              </Button>
            </li>
          )}
        </For>
      </ul>
    </section>
  );
}
