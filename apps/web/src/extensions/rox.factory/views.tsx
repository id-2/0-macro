// SolidJS views for `rox.factory`.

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
  DEFAULT_FACTORY_STATE,
  FACTORY_ROLES,
  type FactoryRole,
  type FactoryState,
  filterFactoryTasks,
  groupTasksByRole,
  isFactoryRole,
  loadFactoryState,
  saveFactoryState,
  type VerdictOutcome,
} from './model';

function verdictBadgeVariant(
  outcome: VerdictOutcome
): 'success' | 'outline' | 'secondary' {
  switch (outcome) {
    case 'approved':
      return 'success';
    case 'changes_requested':
    case 'blocked':
      return 'outline';
    default:
      return 'secondary';
  }
}

export function FactoryPanel(props: ComponentProps): JSX.Element {
  const {
    Badge,
    Card,
    CountBadge,
    EmptyStatePanel,
    Kanban,
    Panel,
    Tabs,
    ToggleSwitch,
    toast,
  } = getExtensionUiKit();
  const t = useHostTranslate(props.host);

  const [tab, setTab] = createSignal<'board' | 'verdicts'>('board');
  const [blockedOnly, setBlockedOnly] = createSignal(false);
  const [state, setState] = createSignal<FactoryState>(DEFAULT_FACTORY_STATE);

  let mutated = false;
  createResource(async () => {
    const loaded = await loadFactoryState(props.host);
    if (!mutated) setState(loaded);
    return loaded;
  });

  const filteredTasks = createMemo(() =>
    filterFactoryTasks(state().tasks, blockedOnly())
  );
  const lanes = createMemo(() => groupTasksByRole(filteredTasks()));
  const blockedCount = createMemo(
    () => state().tasks.filter((task) => task.blocked).length
  );

  const handleMove = async (taskId: string, toLane: string) => {
    if (!isFactoryRole(toLane)) return;
    mutated = true;
    const next: FactoryState = {
      ...state(),
      tasks: state().tasks.map((task) =>
        task.id === taskId ? { ...task, role: toLane as FactoryRole } : task
      ),
    };
    setState(next);
    await saveFactoryState(props.host, next);
    toast.success(t('toast_task_moved', { role: t(`role_${toLane}`) }));
  };

  return (
    <Panel
      class="h-full min-h-0 text-sm text-ink"
      data-testid="factory-panel"
      aria-label={t('aria_factory_panel')}
    >
      <Panel.Header class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <span class="font-semibold text-ink">{t('panel_factory')}</span>
          <CountBadge count={filteredTasks().length} variant="neutral" />
          <Show when={blockedCount() > 0}>
            <Badge
              size="xs"
              variant="outline"
              class="border-failure/35 bg-failure-bg text-failure-ink"
              data-testid="factory-blocked-count"
            >
              {t('badge_blocked')}: {blockedCount()}
            </Badge>
          </Show>
        </div>
        <ToggleSwitch
          size="sm"
          checked={blockedOnly()}
          label={t('filter_blocked_only')}
          aria-label={t('aria_blocked_filter')}
          data-testid="factory-blocked-toggle"
          onChange={(next: boolean) => setBlockedOnly(next)}
        />
      </Panel.Header>

      <Panel.Toolbar>
        <Tabs
          size="sm"
          value={tab()}
          aria-label={t('aria_factory_panel')}
          onChange={(next: 'board' | 'verdicts') => setTab(next)}
          options={[
            {
              value: 'board',
              label: t('tab_board'),
              count: filteredTasks().length,
            },
            {
              value: 'verdicts',
              label: t('tab_verdicts'),
              count: state().verdicts.length,
            },
          ]}
        />
      </Panel.Toolbar>

      <Panel.Body scroll class="min-h-0 p-3">
        <Show
          when={tab() === 'board'}
          fallback={
            <div
              class="flex flex-col gap-2"
              data-testid="factory-verdict-log"
              aria-label={t('aria_verdict_log')}
            >
              <Show
                when={state().verdicts.length > 0}
                fallback={
                  <EmptyStatePanel centered description={t('empty_verdicts')} />
                }
              >
                <For each={state().verdicts}>
                  {(entry) => (
                    <Card variant="outlined">
                      <Card.Body class="flex flex-col gap-1.5 p-3 text-xs">
                        <div class="flex flex-wrap items-center justify-between gap-2">
                          <div class="flex items-center gap-2">
                            <span class="font-mono text-ink-muted">
                              {entry.taskId}
                            </span>
                            <span class="font-semibold text-ink">
                              {entry.prRef}
                            </span>
                            <Badge size="xs" variant="secondary">
                              {t(`role_${entry.role}`)}
                            </Badge>
                          </div>
                          <Badge
                            size="xs"
                            variant={verdictBadgeVariant(entry.outcome)}
                            class={
                              entry.outcome === 'blocked'
                                ? 'border-failure/35 bg-failure-bg text-failure-ink'
                                : entry.outcome === 'changes_requested'
                                  ? 'border-warning/35 bg-warning-bg text-warning-ink'
                                  : undefined
                            }
                          >
                            {t(`verdict_${entry.outcome}`)}
                          </Badge>
                        </div>
                        <p class="text-ink-muted">{entry.note}</p>
                        <span class="text-ink-subtle tabular-nums">
                          {entry.recordedAt}
                        </span>
                      </Card.Body>
                    </Card>
                  )}
                </For>
              </Show>
            </div>
          }
        >
          <Show
            when={filteredTasks().length > 0}
            fallback={
              <EmptyStatePanel centered description={t('empty_tasks')} />
            }
          >
            <div
              class="flex gap-2 overflow-x-auto pb-2"
              data-testid="factory-kanban-board"
            >
              <Kanban
                mode="cross-column"
                onDrop={(drop: {
                  kind: string;
                  id: string;
                  fromLane: string;
                  toLane: string;
                }) => {
                  if (drop.kind === 'card' && drop.fromLane !== drop.toLane) {
                    void handleMove(drop.id, drop.toLane);
                  }
                }}
              >
                <For each={FACTORY_ROLES}>
                  {(role) => (
                    <div
                      class="flex w-52 shrink-0 flex-col"
                      data-testid={`factory-lane-${role}`}
                    >
                      <Kanban.Lane id={role} label={t(`role_${role}`)}>
                        <div class="mb-2 flex items-center justify-between px-1">
                          <span class="text-xs font-semibold text-ink">
                            {t(`role_${role}`)}
                          </span>
                          <CountBadge
                            count={lanes()[role].length}
                            variant="neutral"
                          />
                        </div>
                        <div class="flex flex-col gap-1.5">
                          <For each={lanes()[role]}>
                            {(task) => (
                              <Kanban.Card id={task.id} laneId={role} canDrag>
                                <Kanban.Handle
                                  label={task.title}
                                  class="flex flex-col gap-1.5 rounded border border-edge-muted bg-control p-2.5 text-xs"
                                >
                                  <div class="flex items-center justify-between gap-1">
                                    <span class="font-mono text-ink-subtle">
                                      {task.id}
                                    </span>
                                    <Show when={task.blocked}>
                                      <Badge
                                        size="xs"
                                        variant="outline"
                                        class="border-failure/35 bg-failure-bg text-failure-ink"
                                      >
                                        {t('badge_blocked')}
                                      </Badge>
                                    </Show>
                                  </div>
                                  <span class="font-medium text-ink">
                                    {task.title}
                                  </span>
                                  <Show when={task.prRef}>
                                    {(pr) => (
                                      <Badge size="xs" variant="secondary">
                                        {pr()}
                                      </Badge>
                                    )}
                                  </Show>
                                  <Show when={task.blockedReason}>
                                    {(reason) => (
                                      <span class="text-failure-ink">
                                        {reason()}
                                      </span>
                                    )}
                                  </Show>
                                </Kanban.Handle>
                              </Kanban.Card>
                            )}
                          </For>
                        </div>
                      </Kanban.Lane>
                    </div>
                  )}
                </For>
              </Kanban>
            </div>
          </Show>
        </Show>
      </Panel.Body>
    </Panel>
  );
}
