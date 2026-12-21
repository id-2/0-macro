import { t } from '@app/lib/i18n';
import ArrowUpRightIcon from '@icon/system/regular/arrow-up-right.svg';
import PlayIcon from '@icon/system/regular/play.svg';
import { Button } from '@ui';
import { For, Show } from 'solid-js';
import { type DryRun, dryRunOutcome } from '../core/dry-run';

/**
 * Trying a bot's routine out: what it would do is drafted here and nothing is
 * sent. Its owner's own trial of the routine as it is lets them turn it on.
 */
export function RoutineDryRun(props: {
  /** Its latest trial. */
  run: DryRun | undefined;
  /** It can't be turned on before it is tried out. */
  required: boolean;
  disabled: boolean;
  onStart(): void;
  onOpenRun(runId: string): void;
}) {
  const outcome = () => props.run && dryRunOutcome(props.run);
  const running = () => outcome() === 'running';
  /** Whether what the trial drafted is what the routine would do now. */
  const showsDrafts = () => outcome() === 'ready' || outcome() === 'agents';

  return (
    <section
      aria-label={t('routinesList.dryRun')}
      class="grid min-w-0 gap-3 rounded-xl border border-edge-muted px-4 py-3"
    >
      <div class="flex min-w-0 flex-wrap items-center gap-3">
        <div class="grid min-w-0 flex-1 basis-56 gap-1">
          <span class="text-sm font-medium text-ink">
            {t('routinesList.dryRun')}
          </span>
          <span class="text-sm text-ink-muted" role="status">
            <Show
              when={outcome()}
              fallback={t(
                props.required
                  ? 'routinesList.dryRun_required'
                  : 'routinesList.dryRun_hint'
              )}
            >
              {(outcome) => t(`routinesList.dryRun_${outcome()}`)}
            </Show>
          </span>
        </div>
        <div class="flex shrink-0 gap-2">
          <Show when={props.run}>
            {(run) => (
              <Button
                variant="ghost"
                size="sm"
                onClick={() => props.onOpenRun(run().runId)}
              >
                {t('routinesList.dryRunOpen')}
                <ArrowUpRightIcon class="size-3" />
              </Button>
            )}
          </Show>
          <Button
            variant="secondary"
            size="sm"
            disabled={props.disabled || running()}
            onClick={() => props.onStart()}
          >
            <PlayIcon class="size-3" />
            {t(
              props.run
                ? 'routinesList.dryRunAgain'
                : 'routinesList.dryRunStart'
            )}
          </Button>
        </div>
      </div>
      <Show when={props.run && showsDrafts() && props.run}>
        {(run) => (
          <Show
            when={run().drafts.length > 0}
            fallback={
              <p class="text-sm text-ink-muted">
                {t('routinesList.dryRunNoDrafts')}
              </p>
            }
          >
            <ul
              class="grid min-w-0 gap-2"
              aria-label={t('routinesList.drafts')}
            >
              <For each={run().drafts}>
                {(draft) => (
                  <li class="min-w-0 rounded-lg bg-control px-3 py-2 text-sm">
                    <div class="break-words text-ink">{draft.summary}</div>
                    <Show when={draft.text}>
                      <p class="mt-1 max-h-60 overflow-y-auto whitespace-pre-wrap break-words text-ink-muted">
                        {draft.text}
                      </p>
                    </Show>
                    <Show when={draft.details}>
                      <details class="mt-1 text-ink-muted">
                        <summary>{t('routinesList.draftDetails')}</summary>
                        <pre class="max-h-60 overflow-auto whitespace-pre-wrap break-words text-xs">
                          {draft.details}
                        </pre>
                      </details>
                    </Show>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        )}
      </Show>
    </section>
  );
}
