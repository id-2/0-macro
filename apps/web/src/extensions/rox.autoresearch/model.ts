// Data model and helpers for `rox.autoresearch`.

import type { Host } from '@rox-one/extension-sdk';

export type TrialVerdict = 'keep' | 'discard' | 'revert';

export type StudyStatus = 'running' | 'paused';

export interface ExperimentTrial {
  readonly id: string;
  readonly label: string;
  readonly title: string;
  readonly metricValue: number;
  readonly verdict: TrialVerdict;
  readonly note: string;
}

export interface StudyState {
  readonly studyId: string;
  readonly title: string;
  readonly metricName: string;
  readonly metricUnit: string;
  readonly lowerIsBetter: boolean;
  readonly status: StudyStatus;
  readonly baselineValue: number;
  readonly trials: readonly ExperimentTrial[];
}

export interface StudyChartData {
  readonly mark: 'line';
  readonly config: {
    readonly x: string;
    readonly y: readonly string[];
    readonly title: string;
  };
  readonly stack: boolean;
  readonly title: string;
  readonly scale: 'category';
  readonly categories: readonly string[];
  readonly series: readonly string[];
  readonly points: readonly {
    readonly x: string;
    readonly label: string;
    readonly series: string;
    readonly value: number;
    readonly tip: string;
  }[];
  readonly omitted: number;
}

export const STUDY_STORAGE_KEY = 'autoresearch/study';

export const DEFAULT_STUDY: StudyState = {
  studyId: 'study-latency-1',
  title: 'Cold start optimization',
  metricName: 'Startup time',
  metricUnit: 'ms',
  lowerIsBetter: true,
  status: 'running',
  baselineValue: 420,
  trials: [
    {
      id: 't-1',
      label: 'T1',
      title: 'Lazy load locale bundles',
      metricValue: 356,
      verdict: 'keep',
      note: 'Cut initial parse cost by 64 ms.',
    },
    {
      id: 't-2',
      label: 'T2',
      title: 'Inline icon sprites',
      metricValue: 438,
      verdict: 'discard',
      note: 'Increased initial bundle transfer.',
    },
    {
      id: 't-3',
      label: 'T3',
      title: 'Preconnect API origin',
      metricValue: 312,
      verdict: 'keep',
      note: 'Shaved TLS handshake off first fetch.',
    },
    {
      id: 't-4',
      label: 'T4',
      title: 'Defer schema compile',
      metricValue: 325,
      verdict: 'revert',
      note: 'Caused jitter on first tool call.',
    },
  ],
};

export function bestKeptValue(study: StudyState): number {
  const kept = study.trials.filter((trial) => trial.verdict === 'keep');
  if (kept.length === 0) return study.baselineValue;
  return kept.reduce(
    (best, trial) =>
      study.lowerIsBetter
        ? Math.min(best, trial.metricValue)
        : Math.max(best, trial.metricValue),
    kept[0]?.metricValue ?? study.baselineValue
  );
}

export function buildStudyChartData(
  study: StudyState,
  title: string
): StudyChartData {
  const points = [
    {
      x: 'Baseline',
      label: 'Baseline',
      series: study.metricName,
      value: study.baselineValue,
      tip: `Baseline: ${study.baselineValue} ${study.metricUnit}`,
    },
    ...study.trials.map((trial) => ({
      x: trial.label,
      label: trial.label,
      series: study.metricName,
      value: trial.metricValue,
      tip: `${trial.label}: ${trial.metricValue} ${study.metricUnit} (${trial.verdict})`,
    })),
  ];
  return {
    mark: 'line',
    config: { x: 'trial', y: [study.metricUnit], title },
    stack: false,
    title,
    scale: 'category',
    categories: points.map((p) => p.label),
    series: [study.metricName],
    points,
    omitted: 0,
  };
}

export function buildHarvestSummary(study: StudyState): string {
  const kept = study.trials.filter((trial) => trial.verdict === 'keep');
  const best = bestKeptValue(study);
  const delta = best - study.baselineValue;
  const header = `Study: ${study.title} (${study.studyId})\nMetric: ${study.metricName} ${study.baselineValue} -> ${best} ${study.metricUnit} (delta ${delta >= 0 ? '+' : ''}${delta} ${study.metricUnit})`;
  if (kept.length === 0) {
    return `${header}\nKept trials: none.`;
  }
  const lines = kept.map(
    (trial) =>
      `- ${trial.label}: ${trial.title} (${trial.metricValue} ${study.metricUnit}) - ${trial.note}`
  );
  return `${header}\nKept trials:\n${lines.join('\n')}`;
}

export async function loadStudy(host: Host): Promise<StudyState> {
  const stored = await host.storage.get<StudyState>(STUDY_STORAGE_KEY);
  return stored?.value && Array.isArray(stored.value.trials)
    ? stored.value
    : DEFAULT_STUDY;
}

export async function saveStudy(host: Host, study: StudyState): Promise<void> {
  await host.storage.set(STUDY_STORAGE_KEY, study);
}
