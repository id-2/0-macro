// SolidJS views for `rox.autoresearch`.

import type { ComponentProps } from '@rox-one/extension-sdk';
import { getExtensionUiKit, useHostTranslate } from '@rox-one/extension-sdk/ui';
import {
  createMemo,
  createResource,
  createSignal,
  For,
  type JSX,
  Show,
} from 'solid-js';
import {
  bestKeptValue,
  buildHarvestSummary,
  buildStudyChartData,
  DEFAULT_STUDY,
  loadStudy,
  type StudyState,
  saveStudy,
  type TrialVerdict,
} from './model';

function verdictVariant(
  verdict: TrialVerdict
): 'success' | 'outline' | 'secondary' {
  switch (verdict) {
    case 'keep':
      return 'success';
    case 'revert':
      return 'outline';
    default:
      return 'secondary';
  }
}

export function StudyPanel(props: ComponentProps): JSX.Element {
  const { Badge, Button, Card, EmptyStatePanel, Panel, QueryChart, toast } =
    getExtensionUiKit();
  const t = useHostTranslate(props.host);

  const [study, setStudy] = createSignal<StudyState>(DEFAULT_STUDY);
  const [harvestText, setHarvestText] = createSignal<string | null>(null);

  let mutated = false;
  createResource(async () => {
    const loaded = await loadStudy(props.host);
    if (!mutated) setStudy(loaded);
    return loaded;
  });

  const chartData = createMemo(() =>
    buildStudyChartData(study(), t('chart_title'))
  );
  const bestValue = createMemo(() => bestKeptValue(study()));

  const persist = async (next: StudyState) => {
    mutated = true;
    setStudy(next);
    await saveStudy(props.host, next);
  };

  const handleTogglePause = async () => {
    const nextStatus = study().status === 'running' ? 'paused' : 'running';
    await persist({ ...study(), status: nextStatus });
    toast.success(
      nextStatus === 'paused' ? t('toast_paused') : t('toast_resumed')
    );
  };

  const handleVerdict = async (trialId: string, verdict: TrialVerdict) => {
    const next: StudyState = {
      ...study(),
      trials: study().trials.map((trial) =>
        trial.id === trialId ? { ...trial, verdict } : trial
      ),
    };
    await persist(next);
  };

  const handleHarvest = () => {
    setHarvestText(buildHarvestSummary(study()));
    toast.success(t('toast_harvest_ready'));
  };

  return (
    <Panel
      class="h-full min-h-0 text-sm text-ink"
      data-testid="autoresearch-panel"
      aria-label={t('aria_study_panel')}
    >
      <Panel.Header class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <span class="font-semibold text-ink">{study().title}</span>
          <Badge
            size="xs"
            variant={study().status === 'running' ? 'success' : 'outline'}
            class={
              study().status === 'paused'
                ? 'border-warning/35 bg-warning-bg text-warning-ink'
                : undefined
            }
            data-testid="study-status-badge"
          >
            {t(`status_${study().status}`)}
          </Badge>
        </div>
        <div class="flex items-center gap-2">
          <Button
            size="xs"
            variant="secondary"
            data-testid="study-toggle-status"
            onClick={() => {
              void handleTogglePause();
            }}
          >
            {study().status === 'running'
              ? t('action_pause')
              : t('action_resume')}
          </Button>
          <Button
            size="xs"
            variant="primary"
            data-testid="study-harvest-button"
            onClick={handleHarvest}
          >
            {t('action_harvest')}
          </Button>
        </div>
      </Panel.Header>

      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <div class="grid grid-cols-2 gap-2 text-xs">
          <Card variant="outlined">
            <Card.Body class="flex flex-col gap-0.5 p-2.5">
              <span class="text-ink-muted">{t('label_baseline')}</span>
              <span class="text-base font-semibold text-ink tabular-nums">
                {study().baselineValue} {study().metricUnit}
              </span>
            </Card.Body>
          </Card>
          <Card variant="outlined">
            <Card.Body class="flex flex-col gap-0.5 p-2.5">
              <span class="text-ink-muted">{t('label_best')}</span>
              <span class="text-base font-semibold text-success-ink tabular-nums">
                {bestValue()} {study().metricUnit}
              </span>
            </Card.Body>
          </Card>
        </div>

        <Card variant="outlined" data-testid="study-metric-chart">
          <Card.Body class="p-2">
            <QueryChart data={chartData()} />
          </Card.Body>
        </Card>

        <Show when={harvestText()}>
          {(summary) => (
            <Card
              variant="outlined"
              class="border-accent/35 bg-accent-bg"
              data-testid="study-harvest-summary"
              aria-label={t('aria_harvest_summary')}
            >
              <Card.Body class="flex flex-col gap-1.5 p-3">
                <span class="text-xs font-semibold text-accent">
                  {t('label_harvest_heading')}
                </span>
                <pre class="whitespace-pre-wrap font-mono text-xs text-ink">
                  {summary()}
                </pre>
              </Card.Body>
            </Card>
          )}
        </Show>

        <Show
          when={study().trials.length > 0}
          fallback={
            <EmptyStatePanel centered description={t('empty_trials')} />
          }
        >
          <div class="flex flex-col gap-2">
            <For each={study().trials}>
              {(trial) => (
                <Card
                  variant="outlined"
                  data-testid={`study-trial-${trial.id}`}
                >
                  <Card.Body class="flex flex-col gap-2 p-3 text-xs">
                    <div class="flex flex-wrap items-center justify-between gap-2">
                      <div class="flex items-center gap-2">
                        <span class="font-mono text-ink-subtle">
                          {trial.label}
                        </span>
                        <span class="font-medium text-ink">{trial.title}</span>
                      </div>
                      <div class="flex items-center gap-2">
                        <span class="font-semibold text-ink tabular-nums">
                          {trial.metricValue} {study().metricUnit}
                        </span>
                        <Badge
                          size="xs"
                          variant={verdictVariant(trial.verdict)}
                          class={
                            trial.verdict === 'revert'
                              ? 'border-warning/35 bg-warning-bg text-warning-ink'
                              : undefined
                          }
                        >
                          {t(`verdict_${trial.verdict}`)}
                        </Badge>
                      </div>
                    </div>
                    <p class="text-ink-muted">{trial.note}</p>
                    <div class="flex items-center gap-1.5">
                      <Button
                        size="xs"
                        variant={
                          trial.verdict === 'keep' ? 'primary' : 'secondary'
                        }
                        onClick={() => {
                          void handleVerdict(trial.id, 'keep');
                        }}
                      >
                        {t('action_keep')}
                      </Button>
                      <Button
                        size="xs"
                        variant={
                          trial.verdict === 'discard' ? 'primary' : 'secondary'
                        }
                        onClick={() => {
                          void handleVerdict(trial.id, 'discard');
                        }}
                      >
                        {t('action_discard')}
                      </Button>
                      <Button
                        size="xs"
                        variant={
                          trial.verdict === 'revert' ? 'primary' : 'secondary'
                        }
                        onClick={() => {
                          void handleVerdict(trial.id, 'revert');
                        }}
                      >
                        {t('action_revert')}
                      </Button>
                    </div>
                  </Card.Body>
                </Card>
              )}
            </For>
          </div>
        </Show>
      </Panel.Body>
    </Panel>
  );
}
