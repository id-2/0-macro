// Client model for `rox.activity-board`: grouping, column/filter state,
// freshness/staleness, duplicate-free reconnect reconciliation, dismissals,
// and delete-data.

import type { Host } from '@rox-one/extension-sdk';

export type BoardColumn = 'working' | 'attention' | 'completed' | 'failed';
export type BoardGroupBy = 'project' | 'executor' | 'status';
export type ExecutorHealth = 'connected' | 'offline' | 'reconnecting';
export type CiStatus = 'passing' | 'pending' | 'failing';

export type Freshness =
  | { state: 'live' }
  | { state: 'stale'; sinceMs: number }
  | { state: 'recovering' };

export interface ActivityCard {
  readonly sessionId: string;
  readonly projectId: string;
  readonly projectName: string;
  readonly title: string;
  readonly executorId: string;
  readonly executorHealth: ExecutorHealth;
  readonly column: BoardColumn;
  readonly taskId?: string;
  readonly prNumber?: number;
  readonly prUrl?: string;
  readonly ciStatus?: CiStatus;
  readonly attentionReason?: string;
  readonly completedAtMs?: number;
  readonly sequence: number;
}

export interface BoardState {
  readonly cardsBySession: Map<string, ActivityCard>;
  readonly seenEvents: Set<string>;
  readonly dismissedSessions: Set<string>;
  sourceConnected: boolean;
  disconnectedSinceMs?: number;
  lastConfirmedAtMs?: number;
}

export interface BoardPrefs {
  readonly groupBy: BoardGroupBy;
  readonly columnFilter: BoardColumn | 'all';
  readonly projectFilter: string;
  readonly searchQuery: string;
  readonly collapsedColumns: readonly BoardColumn[];
  readonly showOfflineExecutors: boolean;
  readonly columnOrder: readonly BoardColumn[];
}

export interface BoardGroup {
  readonly key: string;
  readonly label: string;
  readonly cards: ActivityCard[];
}

export const BOARD_COLUMNS: readonly BoardColumn[] = [
  'working',
  'attention',
  'completed',
  'failed',
];

export const BOARD_PREFS_KEY = 'prefs/board';

export const DEFAULT_BOARD_PREFS: BoardPrefs = {
  groupBy: 'project',
  columnFilter: 'all',
  projectFilter: 'all',
  searchQuery: '',
  collapsedColumns: [],
  showOfflineExecutors: true,
  columnOrder: BOARD_COLUMNS,
};

function isBoardColumn(value: unknown): value is BoardColumn {
  return (
    value === 'working' ||
    value === 'attention' ||
    value === 'completed' ||
    value === 'failed'
  );
}

function isBoardGroupBy(value: unknown): value is BoardGroupBy {
  return value === 'project' || value === 'executor' || value === 'status';
}

function normalizeColumnOrder(raw: unknown): BoardColumn[] {
  if (!Array.isArray(raw)) return [...BOARD_COLUMNS];
  const seen = new Set<BoardColumn>();
  const result: BoardColumn[] = [];
  for (const item of raw) {
    if (isBoardColumn(item) && !seen.has(item)) {
      seen.add(item);
      result.push(item);
    }
  }
  for (const col of BOARD_COLUMNS) {
    if (!seen.has(col)) result.push(col);
  }
  return result;
}

export function createBoardState(): BoardState {
  return {
    cardsBySession: new Map(),
    seenEvents: new Set(),
    dismissedSessions: new Set(),
    sourceConnected: true,
  };
}

export function applyBoardEvent(
  state: BoardState,
  eventId: string,
  card: ActivityCard,
  nowMs: number
): boolean {
  if (state.seenEvents.has(eventId)) return false;
  state.seenEvents.add(eventId);
  const existing = state.cardsBySession.get(card.sessionId);
  if (existing && card.sequence < existing.sequence) return false;
  state.cardsBySession.set(card.sessionId, card);
  state.sourceConnected = true;
  state.disconnectedSinceMs = undefined;
  state.lastConfirmedAtMs = nowMs;
  return true;
}

export function moveCardColumn(
  state: BoardState,
  sessionId: string,
  toColumn: BoardColumn,
  nowMs: number
): ActivityCard | undefined {
  const existing = state.cardsBySession.get(sessionId);
  if (!existing) return undefined;
  const updated: ActivityCard = {
    ...existing,
    column: toColumn,
    completedAtMs:
      toColumn === 'completed' ? (existing.completedAtMs ?? nowMs) : undefined,
    sequence: Math.max(existing.sequence + 1, nowMs),
  };
  state.cardsBySession.set(sessionId, updated);
  return updated;
}

export function markSourceDisconnected(state: BoardState, nowMs: number): void {
  if (!state.sourceConnected) return;
  state.sourceConnected = false;
  state.disconnectedSinceMs = state.lastConfirmedAtMs ?? nowMs;
}

export function computeFreshness(
  state: BoardState,
  nowMs: number,
  staleAfterSeconds: number
): Freshness {
  const thresholdMs = staleAfterSeconds * 1000;
  if (!state.sourceConnected) {
    const since = state.disconnectedSinceMs ?? nowMs;
    return nowMs - since >= thresholdMs
      ? { state: 'stale', sinceMs: since }
      : { state: 'recovering' };
  }
  if (
    state.lastConfirmedAtMs !== undefined &&
    nowMs - state.lastConfirmedAtMs >= thresholdMs
  ) {
    return { state: 'stale', sinceMs: state.lastConfirmedAtMs };
  }
  return { state: 'live' };
}

export function filterBoardCards(
  state: BoardState,
  prefs: Pick<
    BoardPrefs,
    'columnFilter' | 'projectFilter' | 'searchQuery' | 'showOfflineExecutors'
  >,
  options: { recentCompletedLimit?: number; focusSessionId?: string } = {}
): ActivityCard[] {
  const query = prefs.searchQuery.trim().toLowerCase();
  const limit = options.recentCompletedLimit;
  const all = [...state.cardsBySession.values()].filter((card) => {
    if (options.focusSessionId && card.sessionId !== options.focusSessionId) {
      return false;
    }
    if (
      card.column === 'attention' &&
      state.dismissedSessions.has(card.sessionId)
    ) {
      return false;
    }
    if (prefs.columnFilter !== 'all' && card.column !== prefs.columnFilter) {
      return false;
    }
    if (
      prefs.projectFilter !== 'all' &&
      card.projectId !== prefs.projectFilter
    ) {
      return false;
    }
    if (query.length > 0) {
      const hay = [
        card.title,
        card.sessionId,
        card.projectName,
        card.projectId,
        card.executorId,
        card.taskId ?? '',
        card.prNumber !== undefined ? `pr #${card.prNumber}` : '',
        card.attentionReason ?? '',
      ]
        .join(' ')
        .toLowerCase();
      if (!hay.includes(query)) return false;
    }
    return true;
  });

  if (limit === undefined) {
    return all;
  }

  const completed = all
    .filter((card) => card.column === 'completed')
    .sort(
      (a, b) =>
        (b.completedAtMs ?? b.sequence) - (a.completedAtMs ?? a.sequence)
    )
    .slice(0, Math.max(0, limit));
  const completedIds = new Set(completed.map((card) => card.sessionId));
  return all.filter(
    (card) => card.column !== 'completed' || completedIds.has(card.sessionId)
  );
}

export function groupCardsByProject(
  state: BoardState
): { projectId: string; projectName: string; cards: ActivityCard[] }[] {
  const map = new Map<
    string,
    { projectId: string; projectName: string; cards: ActivityCard[] }
  >();
  for (const card of state.cardsBySession.values()) {
    const entry = map.get(card.projectId) ?? {
      projectId: card.projectId,
      projectName: card.projectName,
      cards: [],
    };
    entry.cards.push(card);
    map.set(card.projectId, entry);
  }
  return [...map.values()].sort((a, b) =>
    a.projectId.localeCompare(b.projectId)
  );
}

export function groupCards(
  cards: readonly ActivityCard[],
  groupBy: BoardGroupBy,
  columnOrder: readonly BoardColumn[] = BOARD_COLUMNS
): BoardGroup[] {
  if (groupBy === 'status') {
    const byCol = new Map<BoardColumn, ActivityCard[]>();
    for (const col of columnOrder) {
      byCol.set(col, []);
    }
    for (const card of cards) {
      const list = byCol.get(card.column) ?? [];
      list.push(card);
      byCol.set(card.column, list);
    }
    return columnOrder.map((col) => ({
      key: col,
      label: col,
      cards: byCol.get(col) ?? [],
    }));
  }

  const map = new Map<
    string,
    { key: string; label: string; cards: ActivityCard[] }
  >();
  for (const card of cards) {
    const key = groupBy === 'executor' ? card.executorId : card.projectId;
    const label = groupBy === 'executor' ? card.executorId : card.projectName;
    const entry = map.get(key) ?? { key, label, cards: [] };
    entry.cards.push(card);
    map.set(key, entry);
  }
  return [...map.values()].sort((a, b) => a.key.localeCompare(b.key));
}

export function listProjects(
  state: BoardState
): { id: string; name: string }[] {
  const seen = new Map<string, string>();
  for (const card of state.cardsBySession.values()) {
    if (!seen.has(card.projectId)) {
      seen.set(card.projectId, card.projectName);
    }
  }
  return [...seen.entries()]
    .map(([id, name]) => ({ id, name }))
    .sort((a, b) => a.id.localeCompare(b.id));
}

export function reorderList<T>(items: readonly T[], id: T, beforeId?: T): T[] {
  const filtered = items.filter((item) => item !== id);
  if (beforeId === undefined) return [...filtered, id];
  const index = filtered.indexOf(beforeId);
  if (index === -1) return [...filtered, id];
  const next = [...filtered];
  next.splice(index, 0, id);
  return next;
}

export async function loadBoardPrefs(host: Host): Promise<BoardPrefs> {
  const defaultGroupSetting = host.settings.get<string>('group-by');
  const defaultShowOffline =
    host.settings.get<boolean>('show-offline-executors') ?? true;
  const fallbackGroup: BoardGroupBy = isBoardGroupBy(defaultGroupSetting)
    ? defaultGroupSetting
    : 'project';
  try {
    const stored = await host.storage.get<Partial<BoardPrefs>>(BOARD_PREFS_KEY);
    const val = stored?.value;
    if (!val) {
      return {
        ...DEFAULT_BOARD_PREFS,
        groupBy: fallbackGroup,
        showOfflineExecutors: defaultShowOffline,
      };
    }
    return {
      groupBy: isBoardGroupBy(val.groupBy) ? val.groupBy : fallbackGroup,
      columnFilter:
        val.columnFilter === 'all' || isBoardColumn(val.columnFilter)
          ? val.columnFilter
          : 'all',
      projectFilter:
        typeof val.projectFilter === 'string' && val.projectFilter.length > 0
          ? val.projectFilter
          : 'all',
      searchQuery: typeof val.searchQuery === 'string' ? val.searchQuery : '',
      collapsedColumns: Array.isArray(val.collapsedColumns)
        ? val.collapsedColumns.filter(isBoardColumn)
        : [],
      showOfflineExecutors:
        typeof val.showOfflineExecutors === 'boolean'
          ? val.showOfflineExecutors
          : defaultShowOffline,
      columnOrder: normalizeColumnOrder(val.columnOrder),
    };
  } catch {
    return {
      ...DEFAULT_BOARD_PREFS,
      groupBy: fallbackGroup,
      showOfflineExecutors: defaultShowOffline,
    };
  }
}

export async function saveBoardPrefs(
  host: Host,
  prefs: BoardPrefs
): Promise<void> {
  await host.storage.set(BOARD_PREFS_KEY, prefs);
}

export async function loadDismissedSessions(host: Host): Promise<Set<string>> {
  try {
    const keys = await host.storage.list({ prefix: 'dismissals/' });
    const ids = new Set<string>();
    for (const key of keys) {
      ids.add(key.slice('dismissals/'.length));
    }
    return ids;
  } catch {
    return new Set();
  }
}

export async function dismissAttentionCard(
  host: Host,
  sessionId: string
): Promise<void> {
  await host.storage.set(`dismissals/${sessionId}`, {
    dismissedAt: Date.now(),
  });
}

export async function deleteAllActivityBoardData(host: Host): Promise<number> {
  const keys = await host.storage.list();
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}
