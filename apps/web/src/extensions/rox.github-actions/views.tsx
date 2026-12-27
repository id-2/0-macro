import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  ConfirmDialog,
  CountBadge,
  EmptyStatePanel,
  Input,
  Panel,
  QueryChart,
  Tabs,
  toast,
  useHostSetting,
  useHostStorage,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import { createMemo, createSignal, For, Show } from 'solid-js';
import {
  buildPassRateChartData,
  computePassRatePercent,
  filterWorkflowRuns,
  formatDuration,
  markRunStatus,
  RUNS_STORAGE_KEY,
  runOutcomeKey,
  type StatusFilter,
  type WorkflowConclusion,
  type WorkflowRun,
  type WorkflowRunStatus,
} from './model';

function conclusionVariant(
  status: WorkflowRunStatus,
  conclusion: WorkflowConclusion
): 'success' | 'accent' | 'secondary' | 'outline' {
  if (status === 'queued' || status === 'in_progress') return 'secondary';
  if (conclusion === 'success') return 'success';
  if (conclusion === 'failure') return 'accent';
  return 'outline';
}

export function ActionsPanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const maxRuns = useHostSetting<number>(props.host, 'max-runs', 25);
  const runsState = useHostStorage<WorkflowRun[]>(
    props.host,
    RUNS_STORAGE_KEY,
    []
  );
  const [statusFilter, setStatusFilter] = createSignal<StatusFilter>('all');
  const [query, setQuery] = createSignal('');
  const [pendingCancel, setPendingCancel] = createSignal<WorkflowRun | null>(
    null
  );
  const [busyId, setBusyId] = createSignal<number | null>(null);

  const allRuns = () => runsState.value() ?? [];
  const filteredRuns = createMemo(() =>
    filterWorkflowRuns(allRuns(), statusFilter(), query(), maxRuns.value())
  );
  const passRate = createMemo(() => computePassRatePercent(allRuns()));
  const chartData = createMemo(() =>
    buildPassRateChartData(allRuns(), t('label_chart_pass_rate'))
  );
  const hasNetwork = () => props.host.permissions.has('network.connect');
  const hasConnection = () =>
    props.host.permissions.has('connections.use') ||
    props.host.permissions.has('secrets.use');

  const handleRerun = async (run: WorkflowRun) => {
    setBusyId(run.id);
    try {
      const next = markRunStatus(allRuns(), run.id, 'queued', null);
      await runsState.set(next);
      toast.success(
        t('toast_rerun_queued', {
          workflow: run.workflow,
          number: run.runNumber,
        })
      );
    } catch {
      toast.failure(t('error_action_failed'));
    } finally {
      setBusyId(null);
    }
  };

  const handleConfirmCancel = async () => {
    const targetRun = pendingCancel();
    if (!targetRun) return;
    setBusyId(targetRun.id);
    try {
      const next = markRunStatus(
        allRuns(),
        targetRun.id,
        'completed',
        'cancelled'
      );
      await runsState.set(next);
      toast.success(
        t('toast_run_cancelled', {
          workflow: targetRun.workflow,
          number: targetRun.runNumber,
        })
      );
    } catch {
      toast.failure(t('error_action_failed'));
    } finally {
      setBusyId(null);
      setPendingCancel(null);
    }
  };

  return (
    <Panel data-testid="github-actions-panel" aria-label={t('panel_actions')}>
      <Panel.Header class="justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <h3 class="truncate text-sm font-medium text-ink">
            {t('panel_actions')}
          </h3>
          <CountBadge count={filteredRuns().length} variant="neutral" />
          <Badge variant="outline" size="xs">
            {t('label_pass_rate_summary', { rate: passRate() })}
          </Badge>
        </div>
        <div class="flex items-center gap-1.5">
          <Show when={!hasNetwork() || !hasConnection()}>
            <Badge variant="secondary" size="xs">
              {t('label_missing_grants')}
            </Badge>
          </Show>
          <Button
            type="button"
            variant="ghost"
            size="xs"
            disabled={runsState.loading()}
            onClick={() => {
              void runsState.reload();
            }}
          >
            {t('action_refresh')}
          </Button>
        </div>
      </Panel.Header>

      <Panel.Toolbar class="flex-wrap justify-between gap-2">
        <div class="min-w-44 flex-1">
          <Input
            type="search"
            size="sm"
            aria-label={t('label_repo_filter')}
            placeholder={t('placeholder_repo_filter')}
            value={query()}
            onInput={(e: InputEvent & { currentTarget: HTMLInputElement }) =>
              setQuery(e.currentTarget.value)
            }
          />
        </div>
        <Tabs
          size="xs"
          aria-label={t('label_col_status')}
          value={statusFilter()}
          options={[
            { value: 'all', label: t('filter_all') },
            { value: 'completed', label: t('filter_completed') },
            { value: 'in_progress', label: t('filter_in_progress') },
            { value: 'queued', label: t('filter_queued') },
          ]}
          onChange={(next: StatusFilter) => setStatusFilter(next)}
        />
      </Panel.Toolbar>

      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <Show when={chartData()}>{(data) => <QueryChart data={data()} />}</Show>

        <Show
          when={filteredRuns().length > 0}
          fallback={
            <EmptyStatePanel
              centered
              title={t('label_no_runs')}
              description={t('label_no_runs_description')}
            />
          }
        >
          <Card variant="outlined">
            <Card.Body class="overflow-x-auto p-0">
              <table
                class="w-full border-collapse text-left text-xs"
                data-testid="github-actions-table"
              >
                <thead class="border-b border-edge-muted text-ink-muted">
                  <tr>
                    <th class="px-3 py-2 font-medium">
                      {t('label_col_workflow')}
                    </th>
                    <th class="px-3 py-2 font-medium">
                      {t('label_col_branch')}
                    </th>
                    <th class="px-3 py-2 font-medium">
                      {t('label_col_status')}
                    </th>
                    <th class="px-3 py-2 font-medium">{t('label_col_jobs')}</th>
                    <th class="px-3 py-2 font-medium">
                      {t('label_col_duration')}
                    </th>
                    <th class="px-3 py-2 text-right font-medium">
                      {t('label_col_actions')}
                    </th>
                  </tr>
                </thead>
                <tbody class="divide-y divide-edge-muted">
                  <For each={filteredRuns()}>
                    {(run) => (
                      <tr data-testid={`actions-run-${run.id}`}>
                        <td class="px-3 py-2">
                          <div class="font-medium text-ink">
                            {run.workflow} #{run.runNumber}
                          </div>
                          <div class="font-mono text-ink-subtle">
                            {run.repo}
                          </div>
                        </td>
                        <td class="px-3 py-2 font-mono text-ink-muted">
                          {run.branch}
                        </td>
                        <td class="px-3 py-2">
                          <Badge
                            size="xs"
                            variant={conclusionVariant(
                              run.status,
                              run.conclusion
                            )}
                          >
                            {t(runOutcomeKey(run))}
                          </Badge>
                        </td>
                        <td class="px-3 py-2">
                          <div class="flex flex-wrap gap-1">
                            <For each={run.jobs}>
                              {(job) => (
                                <Badge
                                  size="xs"
                                  variant={conclusionVariant(
                                    job.status,
                                    job.conclusion
                                  )}
                                >
                                  {job.matrixLabel
                                    ? `${job.name} (${job.matrixLabel})`
                                    : job.name}
                                </Badge>
                              )}
                            </For>
                          </div>
                        </td>
                        <td class="px-3 py-2 tabular-nums text-ink-muted">
                          {formatDuration(run.durationSeconds)}
                        </td>
                        <td class="px-3 py-2 text-right">
                          <div class="inline-flex items-center gap-1">
                            <Button
                              type="button"
                              variant="secondary"
                              size="xs"
                              disabled={busyId() === run.id}
                              onClick={() => {
                                void handleRerun(run);
                              }}
                            >
                              {t('action_rerun')}
                            </Button>
                            <Show when={run.status !== 'completed'}>
                              <Button
                                type="button"
                                variant="danger-ghost"
                                size="xs"
                                disabled={busyId() === run.id}
                                onClick={() => setPendingCancel(run)}
                              >
                                {t('action_cancel')}
                              </Button>
                            </Show>
                          </div>
                        </td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
            </Card.Body>
          </Card>
        </Show>
      </Panel.Body>

      <ConfirmDialog
        open={pendingCancel() !== null}
        onOpenChange={(open: boolean) => {
          if (!open) setPendingCancel(null);
        }}
        title={t('dialog_cancel_title')}
        body={t('dialog_cancel_description', {
          number: pendingCancel()?.runNumber ?? 0,
          workflow: pendingCancel()?.workflow ?? '',
          branch: pendingCancel()?.branch ?? '',
        })}
        confirmLabel={t('action_confirm_cancel')}
        cancelLabel={t('action_keep_running')}
        tone="danger"
        pending={busyId() !== null}
        onConfirm={() => {
          void handleConfirmCancel();
        }}
      />
    </Panel>
  );
}

export function ActionsThreadRow(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const runsState = useHostStorage<WorkflowRun[]>(
    props.host,
    RUNS_STORAGE_KEY,
    []
  );
  const latest = createMemo(() => (runsState.value() ?? [])[0]);
  const passRate = createMemo(() =>
    computePassRatePercent(runsState.value() ?? [])
  );

  return (
    <Show when={latest()}>
      {(run) => (
        <div
          class="flex items-center gap-1.5 text-xs"
          data-testid="github-actions-thread-row"
        >
          <Badge
            size="xs"
            variant={conclusionVariant(run().status, run().conclusion)}
          >
            {t('label_latest_run', {
              number: run().runNumber,
              status: t(runOutcomeKey(run())),
            })}
          </Badge>
          <Badge size="xs" variant="outline">
            {t('label_pass_rate_summary', { rate: passRate() })}
          </Badge>
        </div>
      )}
    </Show>
  );
}
