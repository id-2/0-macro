// Model helpers for `rox.ext.linear` (D17 + cycle/issue/view browser).

import type { Host } from '@rox-one/extension-sdk';

export interface LinearIssueComment {
  readonly id: string;
  readonly body: string;
  readonly author?: string;
  readonly createdAt: string;
}

export interface LinearIssueData {
  readonly key: string;
  readonly title: string;
  readonly state?: string;
  readonly assignee?: string;
  readonly priority?: string;
  readonly labels?: readonly string[];
  readonly cycleId?: string;
  readonly projectId?: string;
  readonly url?: string;
  readonly comments?: readonly LinearIssueComment[];
}

export interface LinearCycleData {
  readonly id: string;
  readonly name: string;
  readonly startsAt?: string;
  readonly endsAt?: string;
  readonly progress?: number;
}

export interface LinearViewData {
  readonly id: string;
  readonly name: string;
  readonly state?: string;
  readonly assignee?: string;
  readonly cycleId?: string;
  readonly query?: string;
}

export interface LinearProjectData {
  readonly id: string;
  readonly name: string;
  readonly state?: string;
  readonly url?: string;
}

export interface LinearWorkspaceCache {
  readonly issues: readonly LinearIssueData[];
  readonly cycles: readonly LinearCycleData[];
  readonly views: readonly LinearViewData[];
  readonly projects: readonly LinearProjectData[];
}

export interface LinearIssueFilters {
  readonly query: string;
  readonly state: string;
  readonly assignee: string;
  readonly cycleId: string;
}

export const LINEAR_STATES: readonly string[] = [
  'Backlog',
  'Todo',
  'In Progress',
  'In Review',
  'Done',
];

const LINEAR_KEY_RE = /^[A-Z][A-Z0-9]{0,9}-[1-9][0-9]{0,6}$/;
const ISSUES_KEY = 'browser/issues';
const CYCLES_KEY = 'browser/cycles';
const VIEWS_KEY = 'browser/views';
const PROJECTS_KEY = 'browser/projects';

export function isValidIssueKey(raw: string): boolean {
  return LINEAR_KEY_RE.test(raw.trim().toUpperCase());
}

export function safeHttpsUrl(raw: unknown): string | undefined {
  if (typeof raw !== 'string') return undefined;
  const trimmed = raw.trim();
  if (!trimmed.startsWith('https://')) return undefined;
  try {
    const parsed = new URL(trimmed);
    return parsed.protocol === 'https:' ? parsed.toString() : undefined;
  } catch {
    return undefined;
  }
}

export function extractIssueData(result: unknown): LinearIssueData | undefined {
  if (typeof result !== 'object' || result === null) return undefined;
  const container =
    'data' in result ? (result as { data?: unknown }).data : result;
  if (typeof container !== 'object' || container === null) return undefined;
  const obj = container as Record<string, unknown>;
  if (typeof obj.key !== 'string' || typeof obj.title !== 'string')
    return undefined;
  return {
    key: obj.key,
    title: obj.title,
    state: typeof obj.state === 'string' ? obj.state : undefined,
    assignee: typeof obj.assignee === 'string' ? obj.assignee : undefined,
    priority: typeof obj.priority === 'string' ? obj.priority : undefined,
    labels: Array.isArray(obj.labels)
      ? obj.labels.filter((x): x is string => typeof x === 'string')
      : undefined,
    cycleId: typeof obj.cycleId === 'string' ? obj.cycleId : undefined,
    projectId: typeof obj.projectId === 'string' ? obj.projectId : undefined,
    url: safeHttpsUrl(obj.url),
  };
}

export function filterLinearIssues(
  issues: readonly LinearIssueData[],
  filters: LinearIssueFilters
): LinearIssueData[] {
  const q = filters.query.trim().toLowerCase();
  return issues.filter((issue) => {
    if (filters.state && issue.state !== filters.state) return false;
    if (filters.assignee && issue.assignee !== filters.assignee) return false;
    if (filters.cycleId && issue.cycleId !== filters.cycleId) return false;
    if (
      q.length > 0 &&
      !issue.key.toLowerCase().includes(q) &&
      !issue.title.toLowerCase().includes(q)
    ) {
      return false;
    }
    return true;
  });
}

export function collectLinearFacets(issues: readonly LinearIssueData[]): {
  states: string[];
  assignees: string[];
} {
  const stateSet = new Set<string>(LINEAR_STATES);
  const assigneeSet = new Set<string>();
  for (const issue of issues) {
    if (issue.state) stateSet.add(issue.state);
    if (issue.assignee) assigneeSet.add(issue.assignee);
  }
  return {
    states: [...stateSet].sort(),
    assignees: [...assigneeSet].sort(),
  };
}

export async function loadLinearWorkspace(
  host: Host
): Promise<LinearWorkspaceCache> {
  if (!host.permissions.has('connections.use')) {
    return { issues: [], cycles: [], views: [], projects: [] };
  }
  const [issues, cycles, views, projects] = await Promise.all([
    host.storage.get<LinearIssueData[]>(ISSUES_KEY),
    host.storage.get<LinearCycleData[]>(CYCLES_KEY),
    host.storage.get<LinearViewData[]>(VIEWS_KEY),
    host.storage.get<LinearProjectData[]>(PROJECTS_KEY),
  ]);
  return {
    issues: Array.isArray(issues?.value) ? issues.value : [],
    cycles: Array.isArray(cycles?.value) ? cycles.value : [],
    views: Array.isArray(views?.value) ? views.value : [],
    projects: Array.isArray(projects?.value) ? projects.value : [],
  };
}

export async function updateCachedIssue(
  host: Host,
  key: string,
  patch: { state?: string; assignee?: string }
): Promise<LinearIssueData[]> {
  if (!host.permissions.has('connections.use')) return [];
  const stored = await host.storage.get<LinearIssueData[]>(ISSUES_KEY);
  const current = Array.isArray(stored?.value) ? stored.value : [];
  const next = current.map((item) => {
    if (item.key !== key) return item;
    return {
      ...item,
      state: patch.state !== undefined ? patch.state : item.state,
      assignee: patch.assignee !== undefined ? patch.assignee : item.assignee,
    };
  });
  await host.storage.set(ISSUES_KEY, next);
  return next;
}

export async function addCachedIssueComment(
  host: Host,
  key: string,
  body: string
): Promise<LinearIssueData[]> {
  const trimmed = body.trim();
  if (!trimmed || !host.permissions.has('connections.use')) return [];
  const stored = await host.storage.get<LinearIssueData[]>(ISSUES_KEY);
  const current = Array.isArray(stored?.value) ? stored.value : [];
  const comment: LinearIssueComment = {
    id: `local-${Date.now()}`,
    body: trimmed,
    createdAt: new Date().toISOString(),
  };
  const next = current.map((item) => {
    if (item.key !== key) return item;
    const prev = item.comments ?? [];
    return {
      ...item,
      comments: [...prev, comment],
    };
  });
  await host.storage.set(ISSUES_KEY, next);
  return next;
}

export async function diagnoseLinear(
  host: Host
): Promise<{ code: string; messageKey: string }[]> {
  if (!host.permissions.has('connections.use')) {
    return [{ code: 'consent_revoked', messageKey: 'error_consent_revoked' }];
  }
  return [];
}
