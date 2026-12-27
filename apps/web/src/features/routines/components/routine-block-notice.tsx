import { t } from '@app/lib/i18n';
import WarningIcon from '@icon/system/regular/warning-circle.svg';
import { Button } from '@ui';
import { For, Show } from 'solid-js';
import type { BlockReason } from '../core/block-reasons';

/**
 * Why a routine that is on doesn't run. Only repeated failures are lifted
 * here; every other reason goes away with its cause.
 */
export function RoutineBlockNotice(props: {
  reasons: readonly BlockReason[];
  resumeDisabled: boolean;
  onResume(): void;
}) {
  return (
    <section
      aria-label={t('routinesList.blocked')}
      class="grid min-w-0 gap-3 rounded-xl border border-failure/30 bg-failure-bg px-4 py-3"
    >
      <div class="flex min-w-0 gap-2.5">
        <WarningIcon class="mt-0.5 size-4 shrink-0 text-failure" />
        <div class="grid min-w-0 gap-1">
          <span class="text-sm font-medium text-ink">
            {t('routinesList.blocked')}
          </span>
          <For each={props.reasons}>
            {(reason) => (
              <span class="text-sm text-ink-muted">
                {t(`routinesList.blocked_${reason}`)}
              </span>
            )}
          </For>
        </div>
      </div>
      <Show when={props.reasons.includes('failures')}>
        <div class="flex">
          <Button
            size="sm"
            disabled={props.resumeDisabled}
            onClick={() => props.onResume()}
          >
            {t('routinesList.resume')}
          </Button>
        </div>
      </Show>
    </section>
  );
}
