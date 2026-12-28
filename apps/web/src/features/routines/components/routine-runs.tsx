import { t } from '@app/lib/i18n';
import { Button, cn } from '@ui';
import { Skeleton } from '@ui/components/Skeleton';
import { For, Match, Show, Switch } from 'solid-js';
import { latestRuns } from '../core/latest-runs';
import type { RoutineRow } from '../core/types';
import { outcomeLabel } from './routine-run-detail';
import { RunOutcomeIcon } from './run-outcome-icon';

/**
 * The latest run of every routine, newest first. Choosing one opens the
 * routine on its whole history.
 */
export function RoutineRuns(props: {
  rows: readonly RoutineRow[];
  loading: boolean;
  error: boolean;
  /** Narrowed by a search, so an empty list is not one without runs. */
  searching: boolean;
  onOpen(id: string): void;
}) {
  const runs = () => latestRuns(props.rows);
  return (
    <section
      aria-label={t('routinesList.runs')}
      aria-busy={props.loading}
      class="flex min-w-0 flex-col gap-3"
    >
      <Switch>
        <Match when={runs().length > 0}>
          <p class="px-2.5 text-sm text-ink-muted">
            {t('routinesList.runsHint')}
          </p>
          <ul class="flex min-w-0 flex-col gap-0.5">
            <For each={runs()}>
              {({ row, run, running }) => (
                <li>
                  <Button
                    variant="ghost"
                    class="grid h-auto w-full grid-cols-[1rem_minmax(0,1fr)_auto] items-start gap-x-2.5 gap-y-0.5 rounded-[10px] px-2.5 py-2 text-left font-normal touch:min-h-11"
                    onClick={() => props.onOpen(row.id)}
                  >
                    <RunOutcomeIcon
                      outcome={
                        running ? 'running' : (run?.outcome ?? 'running')
                      }
                    />
                    <span class="min-w-0 wrap-break-word text-sm font-medium text-ink">
                      {row.name}
                    </span>
                    <span class="whitespace-nowrap text-xs leading-5 tabular-nums text-ink-muted">
                      {running ? t('routinesList.runningNow') : run?.at}
                    </span>
                    <Show when={!running && run}>
                      {(ended) => (
                        <span
                          class={cn(
                            'col-span-2 col-start-2 line-clamp-2 min-w-0 wrap-break-word text-xs',
                            ended().outcome === 'failed'
                              ? 'text-failure'
                              : 'text-ink-muted'
                          )}
                        >
                          {[
                            outcomeLabel(ended().outcome),
                            ended().reason ?? ended().summary,
                          ]
                            .filter(Boolean)
                            .join(' · ')}
                        </span>
                      )}
                    </Show>
                  </Button>
                </li>
              )}
            </For>
          </ul>
        </Match>
        <Match when={props.loading}>
          <Skeleton.List
            label={t('routinesUi.loadingRuns')}
            variant="entity"
            count={5}
          />
        </Match>
        {/* The page says above that loading failed, with a retry. */}
        <Match when={!props.error}>
          <p
            role="status"
            class="px-4 py-16 text-center text-sm text-ink-muted"
          >
            {props.searching
              ? t('routinesList.noMatches')
              : t('routinesList.runsEmpty')}
          </p>
        </Match>
      </Switch>
    </section>
  );
}
