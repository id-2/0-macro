import type { Host } from '@rox-one/extension-sdk';

export const RUNS_STORAGE_KEY = 'actions/runs';
export const ALLOWED_GITHUB_HOST = 'api.github.com';

export type WorkflowRunStatus = 'queued' | 'in_progress' | 'completed';
export type WorkflowConclusion =
  | 'success'
  | 'failure'
  | 'cancelled'
  | 'skipped'
  | null;
export type StatusFilter = 'all' | WorkflowRunStatus;

export interface WorkflowJob {
  readonly id: number;
  readonly name: string;
  readonly matrixLabel?: string;
  readonly status: WorkflowRunStatus;
  readonly conclusion: WorkflowConclusion;
}

export interface WorkflowRun {
  readonly id: number;
  readonly runNumber: number;
  readonly repo: string;
  readonly workflow: string;
  readonly branch: string;
  readonly status: WorkflowRunStatus;
  readonly conclusion: WorkflowConclusion;
  readonly durationSeconds: number;
  readonly createdAt: string;
  readonly htmlUrl?: string;
  readonly jobs: readonly WorkflowJob[];
}

export interface ActionsChartPoint {
  readonly x: string;
  readonly label: string;
  readonly series: string;
  readonly value: number | null;
  readonly tip: string;
}

export interface ActionsChartData {
  readonly mark: 'line';
  readonly config: {
    readonly x: string;
    readonly y: string[];
    readonly title: string;
  };
  readonly stack: false;
  readonly title: string;
  readonly scale: 'category';
  readonly categories: string[];
  readonly series: string[];
  readonly points: ActionsChartPoint[];
  readonly omitted: number;
}

const REPO_PATTERN = /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/;

export function isValidRepoSlug(repo: string): boolean {
  const trimmed = repo.trim();
  if (trimmed.length < 3 || trimmed.length > 120) return false;
  if (trimmed.includes('..') || trimmed.startsWith('-')) return false;
  return REPO_PATTERN.test(trimmed);
}

export function isSafeGithubHttpsUrl(raw: string | undefined): string | null {
  if (!raw) return null;
  try {
    const parsed = new URL(raw);
    if (parsed.protocol !== 'https:') return null;
    if (parsed.username || parsed.password) return null;
    const host = parsed.hostname.toLowerCase();
    if (host !== 'github.com' && host !== ALLOWED_GITHUB_HOST) return null;
    return parsed.toString();
  } catch {
    return null;
  }
}

export function filterWorkflowRuns(
  runs: readonly WorkflowRun[],
  statusFilter: StatusFilter,
  query: string,
  maxRuns: number
): WorkflowRun[] {
  const normalizedQuery = query.trim().toLowerCase();
  const limit = Math.max(1, Math.min(100, maxRuns));
  return runs
    .filter((run) => {
      if (statusFilter !== 'all' && run.status !== statusFilter) return false;
      if (!normalizedQuery) return true;
      return (
        run.workflow.toLowerCase().includes(normalizedQuery) ||
        run.branch.toLowerCase().includes(normalizedQuery) ||
        run.repo.toLowerCase().includes(normalizedQuery)
      );
    })
    .slice(0, limit);
}

export function computePassRatePercent(runs: readonly WorkflowRun[]): number {
  const completed = runs.filter(
    (run) =>
      run.status === 'completed' &&
      (run.conclusion === 'success' || run.conclusion === 'failure')
  );
  if (completed.length === 0) return 0;
  const passed = completed.filter((run) => run.conclusion === 'success').length;
  return Math.round((passed / completed.length) * 100);
}

export function buildPassRateChartData(
  runs: readonly WorkflowRun[],
  title: string
): ActionsChartData | null {
  const ordered = [...runs]
    .filter((run) => run.status === 'completed')
    .slice(0, 12)
    .reverse();
  if (ordered.length === 0) return null;
  let passedSoFar = 0;
  let decidedSoFar = 0;
  const points: ActionsChartPoint[] = ordered.map((run) => {
    if (run.conclusion === 'success' || run.conclusion === 'failure') {
      decidedSoFar += 1;
      if (run.conclusion === 'success') passedSoFar += 1;
    }
    const rate =
      decidedSoFar > 0 ? Math.round((passedSoFar / decidedSoFar) * 100) : null;
    const label = `#${run.runNumber}`;
    return {
      x: label,
      label,
      series: title,
      value: rate,
      tip:
        rate === null
          ? `${run.workflow} ${label}: skipped/cancelled`
          : `${run.workflow} ${label}: ${rate}%`,
    };
  });
  return {
    mark: 'line',
    config: { x: 'run', y: ['passRate'], title },
    stack: false,
    title,
    scale: 'category',
    categories: points.map((p) => p.label),
    series: [title],
    points,
    omitted: 0,
  };
}

export function markRunStatus(
  runs: readonly WorkflowRun[],
  runId: number,
  nextStatus: WorkflowRunStatus,
  nextConclusion: WorkflowConclusion
): WorkflowRun[] {
  return runs.map((run) =>
    run.id === runId
      ? {
          ...run,
          status: nextStatus,
          conclusion: nextConclusion,
        }
      : run
  );
}

export async function loadWorkflowRuns(host: Host): Promise<WorkflowRun[]> {
  try {
    const entry = await host.storage.get<WorkflowRun[]>(RUNS_STORAGE_KEY);
    return Array.isArray(entry?.value) ? entry.value : [];
  } catch {
    return [];
  }
}

export function formatDuration(seconds: number): string {
  const safe = Math.max(0, Math.floor(seconds));
  const mins = Math.floor(safe / 60);
  const secs = safe % 60;
  return mins > 0 ? `${mins}m ${secs}s` : `${secs}s`;
}

export function runOutcomeKey(run: WorkflowRun): string {
  if (run.status === 'queued') return 'status_queued';
  if (run.status === 'in_progress') return 'status_in_progress';
  if (run.conclusion === 'success') return 'status_success';
  if (run.conclusion === 'failure') return 'status_failure';
  if (run.conclusion === 'cancelled') return 'status_cancelled';
  return 'status_skipped';
}
