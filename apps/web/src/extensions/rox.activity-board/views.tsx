// SolidJS views for `rox.activity-board` using @rox-one/extension-sdk/ui.

import type {
  ComponentProps,
  Host,
  SessionSnapshot,
} from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  CountBadge,
  EmptyStatePanel,
  Input,
  Kanban,
  Panel,
  Select,
  Tabs,
  ToggleSwitch,
  toast,
  useHostSetting,
  useHostTranslate,
  ViewShell,
} from '@rox-one/extension-sdk/ui';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import {
  type ActivityCard,
  applyBoardEvent,
  BOARD_COLUMNS,
  type BoardColumn,
  type BoardGroupBy,
  type BoardPrefs,
  type BoardState,
  type CiStatus,
  computeFreshness,
  createBoardState,
  DEFAULT_BOARD_PREFS,
  dismissAttentionCard,
  filterBoardCards,
  groupCards,
  listProjects,
  loadBoardPrefs,
  loadDismissedSessions,
  moveCardColumn,
  reorderList,
  saveBoardPrefs,
} from './model';

function hydrateColumn(status?: string): BoardColumn {
  switch (status) {
    case 'failed':
    case 'error':
      return 'failed';
    case 'waiting':
      return 'attention';
    case 'done':
    case 'completed':
    case 'closed':
    case 'idle':
      return 'completed';
    default:
      return 'working';
  }
}

function isPermissionError(error: unknown): boolean {
  if (typeof error !== 'object' || error === null) return false;
  const code = (error as { code?: unknown }).code;
  return (
    code === 'permission_denied' ||
    code === 'permission_revoked' ||
    code === 'forbidden'
  );
}

function parseCiStatus(raw: unknown): CiStatus | undefined {
  if (raw === 'passing' || raw === 'pending' || raw === 'failing') return raw;
  return undefined;
}

async function hydrateBoardFromHost(
  host: Host,
  nowMs: number
): Promise<'ok' | 'permission_denied' | 'error'> {
  if (host.context.signal.aborted) return 'ok';
  if (!host.permissions.has('sessions.read')) {
    return 'permission_denied';
  }
  const listFn = host.data?.sessions?.list;
  if (!listFn) return 'ok';
  try {
    const sessions = await listFn({ limit: 50 });
    if (host.context.signal.aborted || !Array.isArray(sessions)) return 'ok';
    let changed = false;
    for (const session of sessions) {
      const extra = session as SessionSnapshot & {
        model?: string;
        modifiedAt?: string;
        prNumber?: number;
        prUrl?: string;
        ciStatus?: string;
        attentionReason?: string;
      };
      const seq =
        (extra.modifiedAt ? Date.parse(extra.modifiedAt) : Number.NaN) || 1;
      const rawTitle = session.ref.title ?? session.ref.id;
      const card: ActivityCard = {
        sessionId: session.ref.id,
        projectId: session.taskId ?? 'workspace',
        projectName: session.taskId ? session.taskId : 'Rox',
        title:
          host.context.locale === 'ru' && rawTitle === 'Agent Session'
            ? 'Сессия агента'
            : rawTitle,
        executorId: extra.model ?? 'Rox',
        executorHealth: session.status === 'failed' ? 'offline' : 'connected',
        column: hydrateColumn(session.status),
        taskId: session.taskId,
        prNumber:
          typeof extra.prNumber === 'number' && Number.isFinite(extra.prNumber)
            ? extra.prNumber
            : undefined,
        prUrl: typeof extra.prUrl === 'string' ? extra.prUrl : undefined,
        ciStatus: parseCiStatus(extra.ciStatus),
        attentionReason:
          typeof extra.attentionReason === 'string'
            ? extra.attentionReason
            : undefined,
        sequence: Number.isFinite(seq) ? seq : 1,
      };
      if (
        applyBoardEvent(
          activeBoard,
          `hydrate:${session.ref.id}:${card.sequence}:${card.column}`,
          card,
          nowMs
        )
      ) {
        changed = true;
      }
    }
    if (changed) notifyBoard();
    return 'ok';
  } catch (err) {
    if (isPermissionError(err)) {
      return 'permission_denied';
    }
    return 'error';
  }
}

let activeBoard: BoardState = createBoardState();
const listeners = new Set<() => void>();

export const getBoardState = () => activeBoard;
export const resetBoardState = () => {
  activeBoard = createBoardState();
  listeners.clear();
};
export const subscribeBoard = (fn: () => void) => {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
};
export const notifyBoard = () => {
  for (const fn of listeners) fn();
};
export const boardListenerCount = () => listeners.size;

function freshnessBadgeVariant(
  state: 'live' | 'stale' | 'recovering'
): 'success' | 'outline' | 'accent' {
  if (state === 'live') return 'success';
  if (state === 'recovering') return 'accent';
  return 'outline';
}

function columnBadgeVariant(
  col: BoardColumn
): 'accent' | 'outline' | 'success' | 'secondary' {
  if (col === 'completed') return 'success';
  if (col === 'working') return 'accent';
  if (col === 'attention') return 'secondary';
  return 'outline';
}

function ciBadgeVariant(status: CiStatus): 'success' | 'accent' | 'outline' {
  if (status === 'passing') return 'success';
  if (status === 'pending') return 'accent';
  return 'outline';
}

function ActivityBoardCard(props: {
  host: Host;
  card: ActivityCard;
  stale: boolean;
  showOfflineExecutors: boolean;
  onDismiss: (sessionId: string) => void;
  onOpenSession: (card: ActivityCard) => void;
}): JSX.Element {
  const t = useHostTranslate(props.host);
  const showExecutor = () =>
    props.showOfflineExecutors || props.card.executorHealth !== 'offline';

  return (
    <div data-testid={`card-${props.card.sessionId}`}>
      <Card variant="filled" class="border-edge-muted bg-surface p-2.5">
        <Card.Header class="gap-1.5 p-0">
          <div class="flex items-start justify-between gap-2">
            <span class="min-w-0 truncate text-sm font-medium text-ink">
              {props.card.title}
            </span>
            <Badge size="xs" variant={columnBadgeVariant(props.card.column)}>
              {t(`column_${props.card.column}`)}
            </Badge>
          </div>
        </Card.Header>
        <Card.Body class="flex flex-wrap items-center gap-1.5 p-0 pt-2 text-xs">
          <Show when={showExecutor()}>
            <Badge
              size="xs"
              variant={
                props.card.executorHealth === 'connected'
                  ? 'secondary'
                  : 'outline'
              }
            >
              {props.card.executorId} (
              {t(`executor_${props.card.executorHealth}`)})
            </Badge>
          </Show>
          <Show when={props.card.taskId}>
            {(taskId) => (
              <Badge size="xs" variant="outline">
                {t('badge_task', { id: taskId() })}
              </Badge>
            )}
          </Show>
          <Show when={props.card.prNumber !== undefined}>
            <Badge size="xs" variant="accent">
              {t('badge_pr', { number: props.card.prNumber ?? 0 })}
            </Badge>
          </Show>
          <Show when={props.card.ciStatus}>
            {(ci) => (
              <Badge size="xs" variant={ciBadgeVariant(ci())}>
                {t(`ci_${ci()}`)}
              </Badge>
            )}
          </Show>
          <Show when={props.card.attentionReason}>
            {(reason) => (
              <Badge size="xs" variant="secondary">
                {reason()}
              </Badge>
            )}
          </Show>
          <Show when={props.stale}>
            <Badge size="xs" variant="outline">
              {t('freshness_recovering')}
            </Badge>
          </Show>
        </Card.Body>
        <Card.Footer class="mt-2 flex items-center justify-end gap-1.5 border-t border-edge-divider p-0 pt-2">
          <Show when={props.card.column === 'attention'}>
            <Button
              size="xs"
              variant="ghost"
              onClick={() => props.onDismiss(props.card.sessionId)}
            >
              {t('action_dismiss_attention')}
            </Button>
          </Show>
          <Button
            size="xs"
            variant="outline"
            onClick={() => props.onOpenSession(props.card)}
          >
            {t('action_open_session')}
          </Button>
        </Card.Footer>
      </Card>
    </div>
  );
}

export function ActivityBoardPanel(props: ComponentProps): JSX.Element {
  const t = useHostTranslate(props.host);
  const [tick, setTick] = createSignal(0);
  const [hasPermission, setHasPermission] = createSignal(
    props.host.permissions.has('sessions.read')
  );
  const [loadError, setLoadError] = createSignal<
    'permission' | 'source' | null
  >(null);
  const [prefs, setPrefs] = createSignal<BoardPrefs>({
    ...DEFAULT_BOARD_PREFS,
    groupBy:
      (props.host.settings.get<BoardGroupBy>('group-by') as BoardGroupBy) ??
      'project',
    showOfflineExecutors:
      props.host.settings.get<boolean>('show-offline-executors') ?? true,
  });

  const focusSessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : undefined;

  onCleanup(subscribeBoard(() => setTick((n) => n + 1)));
  onCleanup(
    props.host.permissions.onChange(() => {
      const allowed = props.host.permissions.has('sessions.read');
      setHasPermission(allowed);
      if (!allowed) setLoadError('permission');
    })
  );

  const persistPrefs = async (next: BoardPrefs) => {
    setPrefs(next);
    try {
      await saveBoardPrefs(props.host, next);
    } catch {
      // Non-fatal: keep in-memory preference for this session.
    }
  };

  const refreshBoard = async () => {
    const result = await hydrateBoardFromHost(props.host, Date.now());
    if (result === 'permission_denied') {
      setHasPermission(false);
      setLoadError('permission');
      toast.alert(t('error_permission_denied'));
    } else if (result === 'error') {
      setLoadError('source');
    } else {
      setLoadError(null);
    }
  };

  createEffect(() => {
    void refreshBoard();
    void (async () => {
      const [loadedPrefs, dismissed] = await Promise.all([
        loadBoardPrefs(props.host),
        loadDismissedSessions(props.host),
      ]);
      if (props.host.context.signal.aborted) return;
      setPrefs(loadedPrefs);
      for (const id of dismissed) {
        activeBoard.dismissedSessions.add(id);
      }
      notifyBoard();
    })();
  });

  const staleAfter = () =>
    Number(props.host.settings.get<number>('stale-after-seconds') ?? 60);
  const recentCompletedLimit = () => {
    const raw = props.host.settings.get<number>('recent-completed-limit');
    return typeof raw === 'number' && Number.isFinite(raw) ? raw : undefined;
  };

  const freshness = createMemo(() => {
    tick();
    return computeFreshness(activeBoard, Date.now(), staleAfter());
  });

  const visibleCards = createMemo(() => {
    tick();
    return filterBoardCards(activeBoard, prefs(), {
      recentCompletedLimit: recentCompletedLimit(),
      focusSessionId: focusSessionId(),
    });
  });

  const groups = createMemo(() => {
    tick();
    return groupCards(visibleCards(), prefs().groupBy, prefs().columnOrder);
  });

  const projects = createMemo(() => {
    tick();
    return listProjects(activeBoard);
  });

  const isCollapsed = (key: string) =>
    prefs().groupBy === 'status' &&
    prefs().collapsedColumns.includes(key as BoardColumn);

  const toggleCollapseColumn = (col: BoardColumn) => {
    const current = prefs().collapsedColumns;
    const nextCollapsed = current.includes(col)
      ? current.filter((c) => c !== col)
      : [...current, col];
    void persistPrefs({ ...prefs(), collapsedColumns: nextCollapsed });
  };

  const handleDismiss = async (sessionId: string) => {
    try {
      await dismissAttentionCard(props.host, sessionId);
      activeBoard.dismissedSessions.add(sessionId);
      notifyBoard();
      toast.success(t('toast_attention_dismissed'));
    } catch {
      toast.alert(t('error_permission_denied'));
    }
  };

  const handleOpenSession = async (card: ActivityCard) => {
    await props.host.ui.open('session-board', {
      type: 'agent-session',
      id: card.sessionId,
      title: card.title,
    });
  };

  const handleKanbanDrop = (drop: {
    kind: 'lane' | 'card';
    id: string;
    toLane: string;
    beforeId?: string;
  }) => {
    if (drop.kind === 'lane' && prefs().groupBy === 'status') {
      const nextOrder = reorderList(
        prefs().columnOrder,
        drop.id as BoardColumn,
        drop.beforeId as BoardColumn | undefined
      );
      void persistPrefs({ ...prefs(), columnOrder: nextOrder });
      return;
    }
    if (
      drop.kind === 'card' &&
      prefs().groupBy === 'status' &&
      BOARD_COLUMNS.includes(drop.toLane as BoardColumn)
    ) {
      const targetColumn = drop.toLane as BoardColumn;
      const moved = moveCardColumn(
        activeBoard,
        drop.id,
        targetColumn,
        Date.now()
      );
      if (moved) {
        notifyBoard();
        toast.success(
          t('toast_card_moved', { column: t(`column_${targetColumn}`) })
        );
      }
    }
  };

  const projectOptions = createMemo(() => [
    { id: 'all', name: t('filter_all_projects') },
    ...projects(),
  ]);

  return (
    <ViewShell
      aside={false}
      class="flex size-full min-h-0 flex-col bg-panel text-ink"
      data-testid="activity-board-panel"
      aria-label={t('aria_board_region')}
    >
      <ViewShell.Main class="flex min-h-0 flex-1 flex-col">
        <ViewShell.Header class="flex flex-col gap-2 border-b border-edge-divider px-3 py-2.5">
          <div class="flex flex-wrap items-center gap-2">
            <h3 class="text-sm font-semibold text-ink">{t('panel_board')}</h3>
            <CountBadge count={visibleCards().length} variant="neutral" />
            <div data-testid="activity-board-freshness">
              <Badge
                size="xs"
                variant={freshnessBadgeVariant(freshness().state)}
              >
                <Show
                  when={freshness().state === 'stale'}
                  fallback={
                    <span>
                      {t(
                        freshness().state === 'recovering'
                          ? 'freshness_recovering'
                          : 'freshness_live'
                      )}
                    </span>
                  }
                >
                  <span>
                    {t('freshness_stale', {
                      time: new Date(
                        (freshness() as { state: 'stale'; sinceMs: number })
                          .sinceMs
                      ).toISOString(),
                    })}
                  </span>
                </Show>
              </Badge>
            </div>
            <div class="ml-auto flex items-center gap-1.5">
              <Button
                size="xs"
                variant="outline"
                onClick={() => {
                  void refreshBoard();
                }}
              >
                {t('action_refresh')}
              </Button>
            </div>
          </div>

          <div class="flex flex-wrap items-center gap-2">
            <Tabs
              aria-label={t('aria_group_by')}
              size="xs"
              value={prefs().groupBy}
              onChange={(value: BoardGroupBy) => {
                void persistPrefs({ ...prefs(), groupBy: value });
              }}
              options={[
                { value: 'project', label: t('setting_group-by_project') },
                { value: 'executor', label: t('setting_group-by_executor') },
                { value: 'status', label: t('setting_group-by_status') },
              ]}
            />
            <Tabs
              aria-label={t('aria_filter_column')}
              size="xs"
              value={prefs().columnFilter}
              onChange={(value: BoardColumn | 'all') => {
                void persistPrefs({ ...prefs(), columnFilter: value });
              }}
              options={[
                { value: 'all', label: t('filter_all_columns') },
                { value: 'working', label: t('column_working') },
                { value: 'attention', label: t('column_attention') },
                { value: 'completed', label: t('column_completed') },
                { value: 'failed', label: t('column_failed') },
              ]}
            />
            <div class="min-w-44 flex-1">
              <Input
                size="sm"
                type="search"
                aria-label={t('aria_search_cards')}
                placeholder={t('filter_search_placeholder')}
                value={prefs().searchQuery}
                onInput={(event: InputEvent) => {
                  const target = event.currentTarget as HTMLInputElement;
                  void persistPrefs({ ...prefs(), searchQuery: target.value });
                }}
              />
            </div>
            <Show when={projects().length > 1}>
              <Select
                options={projectOptions()}
                optionValue="id"
                optionTextValue="name"
                aria-label={t('aria_filter_project')}
                value={
                  projectOptions().find(
                    (p) => p.id === prefs().projectFilter
                  ) ?? projectOptions()[0]
                }
                onChange={(opt: { id: string; name: string } | null) => {
                  void persistPrefs({
                    ...prefs(),
                    projectFilter: opt?.id ?? 'all',
                  });
                }}
              >
                <Select.Trigger class="h-7 w-40 text-xs">
                  <Select.Value>
                    {(state?: {
                      selectedOption?: () => { id: string; name: string };
                    }) => state?.selectedOption?.()?.name}
                  </Select.Value>
                  <Select.Icon />
                </Select.Trigger>
                <Select.Content>
                  <Select.Listbox />
                </Select.Content>
              </Select>
            </Show>
            <ToggleSwitch
              size="xs"
              checked={prefs().showOfflineExecutors}
              label={t('setting_show-offline-executors_label')}
              onChange={(checked: boolean) => {
                void persistPrefs({
                  ...prefs(),
                  showOfflineExecutors: checked,
                });
              }}
            />
          </div>
        </ViewShell.Header>

        <ViewShell.Content class="min-h-0 flex-1 overflow-auto p-3">
          <Show
            when={hasPermission() && loadError() !== 'permission'}
            fallback={
              <div role="alert" data-testid="activity-board-permission-denied">
                <Card variant="outlined" class="border-edge-muted p-4">
                  <EmptyStatePanel
                    centered
                    title={t('error_permission_denied')}
                  >
                    <p class="text-sm text-ink-muted">
                      {t('error_permission_denied')}
                    </p>
                  </EmptyStatePanel>
                </Card>
              </div>
            }
          >
            <Show when={loadError() === 'source'}>
              <Card
                variant="outlined"
                class="mb-3 border-edge-muted px-3 py-2 text-xs text-ink-muted"
                role="status"
              >
                {t('error_source_lost')}
              </Card>
            </Show>

            <Show
              when={visibleCards().length > 0 || prefs().groupBy === 'status'}
              fallback={
                <EmptyStatePanel centered title={t('ui_empty')}>
                  <p class="text-sm text-ink-muted">{t('ui_empty')}</p>
                </EmptyStatePanel>
              }
            >
              <Kanban mode="ordered" onDrop={handleKanbanDrop}>
                <div class="flex min-h-0 flex-wrap gap-3">
                  <For each={groups()}>
                    {(group) => {
                      const groupTitle = () =>
                        prefs().groupBy === 'status'
                          ? t(`column_${group.key}`)
                          : group.label;
                      return (
                        <section
                          data-testid={`project-group-${group.key}`}
                          class="flex min-w-64 flex-1 flex-col"
                        >
                          <Kanban.Lane
                            id={group.key}
                            label={groupTitle()}
                            canReorder={prefs().groupBy === 'status'}
                            class="w-full gap-2"
                          >
                            <div class="flex items-center justify-between gap-2 px-1">
                              <div class="flex min-w-0 items-center gap-2">
                                <h4 class="truncate text-xs font-semibold text-ink">
                                  {groupTitle()}
                                </h4>
                                <CountBadge
                                  count={group.cards.length}
                                  variant="neutral"
                                />
                              </div>
                              <Show when={prefs().groupBy === 'status'}>
                                <Button
                                  size="xs"
                                  variant="ghost"
                                  onClick={() =>
                                    toggleCollapseColumn(
                                      group.key as BoardColumn
                                    )
                                  }
                                >
                                  {t(
                                    isCollapsed(group.key)
                                      ? 'action_expand_column'
                                      : 'action_collapse_column'
                                  )}
                                </Button>
                              </Show>
                            </div>
                            <Show when={!isCollapsed(group.key)}>
                              <div class="flex flex-col gap-2">
                                <For each={group.cards}>
                                  {(card) => (
                                    <Kanban.Card
                                      id={card.sessionId}
                                      laneId={group.key}
                                      canDrag={prefs().groupBy === 'status'}
                                    >
                                      <ActivityBoardCard
                                        host={props.host}
                                        card={card}
                                        stale={freshness().state !== 'live'}
                                        showOfflineExecutors={
                                          prefs().showOfflineExecutors
                                        }
                                        onDismiss={(sessionId) => {
                                          void handleDismiss(sessionId);
                                        }}
                                        onOpenSession={(targetCard) => {
                                          void handleOpenSession(targetCard);
                                        }}
                                      />
                                    </Kanban.Card>
                                  )}
                                </For>
                              </div>
                            </Show>
                          </Kanban.Lane>
                        </section>
                      );
                    }}
                  </For>
                </div>
              </Kanban>
            </Show>
          </Show>
        </ViewShell.Content>
      </ViewShell.Main>
    </ViewShell>
  );
}

export function SessionBoardPanel(props: ComponentProps): JSX.Element {
  return <ActivityBoardPanel host={props.host} target={props.target} />;
}

export function ActivityBoardSettingsPage(props: ComponentProps): JSX.Element {
  const t = useHostTranslate(props.host);
  const staleSetting = useHostSetting<number>(
    props.host,
    'stale-after-seconds',
    60
  );
  const groupSetting = useHostSetting<string>(
    props.host,
    'group-by',
    'project'
  );
  const limitSetting = useHostSetting<number>(
    props.host,
    'recent-completed-limit',
    6
  );
  const offlineSetting = useHostSetting<boolean>(
    props.host,
    'show-offline-executors',
    true
  );

  return (
    <Panel class="size-full" data-testid="activity-board-settings">
      <Panel.Header>
        <h3 class="text-sm font-semibold text-ink">{t('panel_settings')}</h3>
      </Panel.Header>
      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <p class="text-xs text-ink-muted">{t('help_overview')}</p>
        <Card variant="outlined" class="flex flex-col gap-3 p-3">
          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink">
              {t('setting_group-by_label')}
            </span>
            <Tabs
              aria-label={t('setting_group-by_label')}
              size="xs"
              value={groupSetting.value()}
              onChange={(value: string) => {
                void groupSetting.set(value);
              }}
              options={[
                { value: 'project', label: t('setting_group-by_project') },
                { value: 'executor', label: t('setting_group-by_executor') },
                { value: 'status', label: t('setting_group-by_status') },
              ]}
            />
          </div>
          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink">
              {t('setting_stale-after-seconds_label')}
            </span>
            <Input
              size="sm"
              type="number"
              min={15}
              max={900}
              aria-label={t('setting_stale-after-seconds_label')}
              value={String(staleSetting.value())}
              onChange={(event: Event) => {
                const raw = Number(
                  (event.currentTarget as HTMLInputElement).value
                );
                if (Number.isFinite(raw)) {
                  void staleSetting.set(Math.min(900, Math.max(15, raw)));
                }
              }}
            />
            <span class="text-xs text-ink-muted">
              {t('setting_stale-after-seconds_help')}
            </span>
          </div>
          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink">
              {t('setting_recent-completed-limit_label')}
            </span>
            <Input
              size="sm"
              type="number"
              min={0}
              max={50}
              aria-label={t('setting_recent-completed-limit_label')}
              value={String(limitSetting.value())}
              onChange={(event: Event) => {
                const raw = Number(
                  (event.currentTarget as HTMLInputElement).value
                );
                if (Number.isFinite(raw)) {
                  void limitSetting.set(Math.min(50, Math.max(0, raw)));
                }
              }}
            />
          </div>
          <ToggleSwitch
            size="md"
            checked={offlineSetting.value()}
            label={t('setting_show-offline-executors_label')}
            onChange={(checked: boolean) => {
              void offlineSetting.set(checked);
            }}
          />
        </Card>
      </Panel.Body>
    </Panel>
  );
}
