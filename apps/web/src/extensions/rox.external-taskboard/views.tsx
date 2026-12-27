// SolidJS views for `rox.external-taskboard` (B19): interactive Kanban
// drag-and-drop board, label/assignee filters, list view, and issue detail drawer.

import type { ComponentProps } from '@rox-one/extension-sdk';
import { getExtensionUiKit, useHostTranslate } from '@rox-one/extension-sdk/ui';
import {
  createMemo,
  createResource,
  createSignal,
  For,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import {
  collectBoardFacets,
  type ExternalWorkItem,
  filterBoardItems,
  groupKanban,
  isStatusCategory,
  loadCachedBoard,
  moveItemCategory,
  STATUS_CATEGORIES,
  type StatusCategory,
  safeHttpsUrl,
} from './model';

const ALL_VALUE = '__all__';
const listeners = new Set<() => void>();

export const subscribeTaskboard = (fn: () => void) => {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
};
export const notifyTaskboard = () => {
  for (const fn of listeners) fn();
};
export const clearTaskboardListeners = () => {
  listeners.clear();
};
export const taskboardListenerCount = () => listeners.size;

export function ExternalBoardPanel(props: ComponentProps): JSX.Element {
  const {
    Badge,
    Button,
    ButtonGroup,
    Card,
    CountBadge,
    Dialog,
    EmptyStatePanel,
    Input,
    Kanban,
    Panel,
    Select,
    SplitPanel,
    toast,
  } = getExtensionUiKit();
  const t = useHostTranslate(props.host);
  const projectId = () => props.target?.id ?? 'default';
  const defaultLayout = () =>
    props.host.settings.get<string>('default-layout') === 'list'
      ? 'list'
      : 'board';
  const [layout, setLayout] = createSignal<'list' | 'board'>(defaultLayout());
  const [query, setQuery] = createSignal('');
  const [labelFilter, setLabelFilter] = createSignal('');
  const [assigneeFilter, setAssigneeFilter] = createSignal('');
  const [selectedId, setSelectedId] = createSignal<string | undefined>(
    undefined
  );

  const [data, { refetch }] = createResource(projectId, (pid) =>
    loadCachedBoard(props.host, pid)
  );
  onCleanup(
    subscribeTaskboard(async () => {
      await refetch();
    })
  );

  const allItems = createMemo(() => data()?.items ?? []);
  const facets = createMemo(() => collectBoardFacets(allItems()));
  const filteredItems = createMemo(() =>
    filterBoardItems(allItems(), {
      query: query(),
      label: labelFilter(),
      assignee: assigneeFilter(),
    })
  );
  const columns = createMemo(() => groupKanban(filteredItems()));
  const selectedItem = createMemo<ExternalWorkItem | undefined>(() => {
    const id = selectedId();
    if (!id) return undefined;
    return allItems().find((row) => row.externalId === id);
  });

  const hasFilters = () =>
    Boolean(query().trim() || labelFilter() || assigneeFilter());

  const clearFilters = () => {
    setQuery('');
    setLabelFilter('');
    setAssigneeFilter('');
  };

  const handleMove = async (externalId: string, toLane: string) => {
    if (!isStatusCategory(toLane)) return;
    await moveItemCategory(props.host, projectId(), externalId, toLane);
    await refetch();
    toast.success(
      t('detail_moved', {
        id: externalId,
        column: t(`category_${toLane}`),
      })
    );
  };

  const labelOptions = createMemo(() => [
    { value: ALL_VALUE, label: t('filter_label_all') },
    ...facets().labels.map((label) => ({ value: label, label })),
  ]);
  const assigneeOptions = createMemo(() => [
    { value: ALL_VALUE, label: t('filter_assignee_all') },
    ...facets().assignees.map((assignee) => ({
      value: assignee,
      label: assignee,
    })),
  ]);
  const columnOptions = createMemo(() =>
    STATUS_CATEGORIES.map((cat) => ({
      value: cat,
      label: t(`category_${cat}`),
    }))
  );

  const syncStatusText = () => {
    const sync = data()?.syncState;
    if (!sync) return t('status_idle');
    return t(`status_${sync.status}`, {
      count: sync.itemsLoaded,
      pages: sync.pagesDone,
    });
  };

  return (
    <Panel class="h-full min-h-0" data-testid="external-taskboard-panel">
      <Panel.Header class="flex-wrap justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <span class="truncate text-sm font-semibold text-ink">
            {t('panel_board')}
          </span>
          <CountBadge count={filteredItems().length} variant="neutral" />
          <Badge
            size="xs"
            variant="outline"
            data-testid="taskboard-sync-status"
          >
            {syncStatusText()}
          </Badge>
        </div>

        <ButtonGroup size="xs" variant="secondary">
          <ButtonGroup.Button
            data-testid="layout-list-btn"
            aria-pressed={layout() === 'list'}
            variant={layout() === 'list' ? 'primary' : 'secondary'}
            onClick={() => setLayout('list')}
          >
            {t('layout_list')}
          </ButtonGroup.Button>
          <ButtonGroup.Divider />
          <ButtonGroup.Button
            data-testid="layout-board-btn"
            aria-pressed={layout() === 'board'}
            variant={layout() === 'board' ? 'primary' : 'secondary'}
            onClick={() => setLayout('board')}
          >
            {t('layout_board')}
          </ButtonGroup.Button>
        </ButtonGroup>
      </Panel.Header>

      <Panel.Toolbar class="flex flex-wrap items-center gap-2">
        <div class="min-w-40 flex-1">
          <Input
            type="search"
            size="sm"
            aria-label={t('ui_search_placeholder')}
            placeholder={t('ui_search_placeholder')}
            data-testid="taskboard-search-input"
            value={query()}
            onInput={(e: InputEvent & { currentTarget: HTMLInputElement }) =>
              setQuery(e.currentTarget.value)
            }
          />
        </div>
        <div class="w-36">
          <Select
            options={labelOptions()}
            optionValue="value"
            optionTextValue="label"
            value={
              labelOptions().find(
                (o) => o.value === (labelFilter() || ALL_VALUE)
              ) ?? labelOptions()[0]
            }
            onChange={(opt: { value: string; label: string } | null) => {
              if (!opt) return;
              setLabelFilter(opt.value === ALL_VALUE ? '' : opt.value);
            }}
          >
            <Select.Trigger aria-label={t('detail_labels')}>
              <Select.Value<{ value: string; label: string }>>
                {(state: {
                  selectedOption?: () =>
                    | { value: string; label: string }
                    | undefined;
                }) => state?.selectedOption?.()?.label ?? ''}
              </Select.Value>
              <Select.Icon />
            </Select.Trigger>
            <Select.Content>
              <Select.Listbox />
            </Select.Content>
          </Select>
        </div>
        <div class="w-36">
          <Select
            options={assigneeOptions()}
            optionValue="value"
            optionTextValue="label"
            value={
              assigneeOptions().find(
                (o) => o.value === (assigneeFilter() || ALL_VALUE)
              ) ?? assigneeOptions()[0]
            }
            onChange={(opt: { value: string; label: string } | null) => {
              if (!opt) return;
              setAssigneeFilter(opt.value === ALL_VALUE ? '' : opt.value);
            }}
          >
            <Select.Trigger aria-label={t('detail_assignee')}>
              <Select.Value<{ value: string; label: string }>>
                {(state: {
                  selectedOption?: () =>
                    | { value: string; label: string }
                    | undefined;
                }) => state?.selectedOption?.()?.label ?? ''}
              </Select.Value>
              <Select.Icon />
            </Select.Trigger>
            <Select.Content>
              <Select.Listbox />
            </Select.Content>
          </Select>
        </div>
        <Show when={hasFilters()}>
          <Button size="xs" variant="ghost" onClick={clearFilters}>
            {t('filter_clear')}
          </Button>
        </Show>
      </Panel.Toolbar>

      <Panel.Body class="min-h-0 overflow-auto p-2">
        <Show
          when={allItems().length > 0}
          fallback={<EmptyStatePanel centered description={t('ui_empty')} />}
        >
          <Show
            when={filteredItems().length > 0}
            fallback={
              <EmptyStatePanel
                centered
                description={t('ui_empty_filtered')}
                primaryAction={{
                  label: t('filter_clear'),
                  onClick: clearFilters,
                }}
              />
            }
          >
            <Show
              when={layout() === 'board'}
              fallback={
                <ul
                  class="flex flex-col gap-1.5"
                  data-testid="taskboard-list-view"
                >
                  <For each={filteredItems()}>
                    {(item) => (
                      <li>
                        <Card variant="outlined">
                          <Card.Body class="flex flex-wrap items-center justify-between gap-2 p-2.5">
                            <Button
                              variant="ghost"
                              size="sm"
                              class="h-auto min-w-0 flex-1 justify-start whitespace-normal px-1 py-0.5 text-left"
                              onClick={() => setSelectedId(item.externalId)}
                            >
                              <span class="font-mono text-xs text-ink-subtle">
                                {item.externalId}
                              </span>
                              <span class="truncate text-sm font-medium text-ink">
                                {item.title}
                              </span>
                            </Button>
                            <div class="flex flex-wrap items-center gap-1.5">
                              <Badge size="xs" variant="secondary">
                                {item.statusId}
                              </Badge>
                              <Show when={item.assignee}>
                                {(assignee) => (
                                  <Badge size="xs" variant="outline">
                                    {assignee()}
                                  </Badge>
                                )}
                              </Show>
                            </div>
                          </Card.Body>
                        </Card>
                      </li>
                    )}
                  </For>
                </ul>
              }
            >
              <div
                class="flex min-h-0 gap-2 overflow-x-auto pb-2"
                data-testid="taskboard-kanban-view"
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
                  <For each={STATUS_CATEGORIES}>
                    {(cat) => (
                      <div
                        data-testid={`kanban-col-${cat}`}
                        class="flex shrink-0"
                      >
                        <Kanban.Lane id={cat} label={t(`category_${cat}`)}>
                          <header class="mb-2 flex items-center justify-between gap-2 px-1">
                            <h4 class="text-xs font-semibold text-ink">
                              {t(`category_${cat}`)}
                            </h4>
                            <CountBadge
                              count={columns()[cat].length}
                              variant="neutral"
                            />
                          </header>
                          <div class="flex flex-col gap-1.5">
                            <For each={columns()[cat]}>
                              {(item) => (
                                <Kanban.Card
                                  id={item.externalId}
                                  laneId={cat}
                                  canDrag
                                  onClick={() => setSelectedId(item.externalId)}
                                >
                                  <Kanban.Handle
                                    label={item.title}
                                    class="flex flex-col gap-1.5 p-2.5"
                                  >
                                    <div class="flex items-center justify-between gap-2">
                                      <span class="font-mono text-xs text-ink-subtle">
                                        {item.externalId}
                                      </span>
                                      <Badge size="xs" variant="outline">
                                        {item.source}
                                      </Badge>
                                    </div>
                                    <Button
                                      variant="ghost"
                                      size="sm"
                                      class="h-auto justify-start whitespace-normal px-0 py-0 text-left text-sm font-medium text-ink"
                                      onClick={() =>
                                        setSelectedId(item.externalId)
                                      }
                                    >
                                      {item.title}
                                    </Button>
                                    <div class="flex flex-wrap items-center gap-1">
                                      <Show when={item.assignee}>
                                        {(assignee) => (
                                          <Badge size="xs" variant="secondary">
                                            {assignee()}
                                          </Badge>
                                        )}
                                      </Show>
                                      <For each={item.labels}>
                                        {(label) => (
                                          <Badge size="xs" variant="outline">
                                            {label}
                                          </Badge>
                                        )}
                                      </For>
                                    </div>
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
        </Show>
      </Panel.Body>

      <Show when={selectedItem()}>
        {(item) => {
          const safeHref = () => safeHttpsUrl(item().url);
          return (
            <Dialog
              open={true}
              aria-label={t('detail_title')}
              onOpenChange={(open: boolean) => {
                if (!open) setSelectedId(undefined);
              }}
            >
              <SplitPanel.Root data-testid="taskboard-detail-drawer">
                <SplitPanel.Header class="justify-between gap-2">
                  <div class="flex min-w-0 items-center gap-2">
                    <span class="font-mono text-xs text-ink-subtle">
                      {item().externalId}
                    </span>
                    <Dialog.Title class="truncate text-sm font-semibold text-ink">
                      {item().title}
                    </Dialog.Title>
                  </div>
                  <Badge size="xs" variant="outline">
                    {item().source}
                  </Badge>
                </SplitPanel.Header>

                <SplitPanel.Body class="flex flex-col gap-3 p-4">
                  <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
                    <div>
                      <span class="mb-1 block text-xs text-ink-subtle">
                        {t('detail_status')}
                      </span>
                      <Select
                        options={columnOptions()}
                        optionValue="value"
                        optionTextValue="label"
                        value={
                          columnOptions().find(
                            (o) => o.value === item().statusCategory
                          ) ?? columnOptions()[0]
                        }
                        onChange={(
                          opt: { value: StatusCategory; label: string } | null
                        ) => {
                          if (!opt) return;
                          void handleMove(item().externalId, opt.value);
                        }}
                      >
                        <Select.Trigger aria-label={t('detail_status')}>
                          <Select.Value<{
                            value: StatusCategory;
                            label: string;
                          }>>
                            {(state: {
                              selectedOption?: () =>
                                | { value: StatusCategory; label: string }
                                | undefined;
                            }) => state?.selectedOption?.()?.label ?? ''}
                          </Select.Value>
                          <Select.Icon />
                        </Select.Trigger>
                        <Select.Content portalScope="local">
                          <Select.Listbox />
                        </Select.Content>
                      </Select>
                    </div>
                    <div>
                      <span class="mb-1 block text-xs text-ink-subtle">
                        {t('detail_assignee')}
                      </span>
                      <p class="text-sm text-ink">
                        {item().assignee ?? t('detail_unassigned')}
                      </p>
                    </div>
                  </div>

                  <div>
                    <span class="mb-1 block text-xs text-ink-subtle">
                      {t('detail_labels')}
                    </span>
                    <Show
                      when={item().labels.length > 0}
                      fallback={
                        <p class="text-xs text-ink-muted">
                          {t('detail_no_labels')}
                        </p>
                      }
                    >
                      <div class="flex flex-wrap gap-1.5">
                        <For each={item().labels}>
                          {(label) => (
                            <Badge size="xs" variant="secondary">
                              {label}
                            </Badge>
                          )}
                        </For>
                      </div>
                    </Show>
                  </div>

                  <Show when={safeHref()}>
                    {(href) => (
                      <a
                        href={href()}
                        rel="noopener noreferrer"
                        target="_blank"
                        class="text-xs font-medium text-link"
                      >
                        {t('detail_open_external')}
                      </a>
                    )}
                  </Show>
                </SplitPanel.Body>

                <Dialog.Footer>
                  <Button
                    size="sm"
                    variant="secondary"
                    data-testid="taskboard-detail-close-btn"
                    onClick={() => setSelectedId(undefined)}
                  >
                    {t('detail_close')}
                  </Button>
                </Dialog.Footer>
              </SplitPanel.Root>
            </Dialog>
          );
        }}
      </Show>
    </Panel>
  );
}

export function TaskboardSettingsPage(props: ComponentProps): JSX.Element {
  const { Badge, Card, Panel } = getExtensionUiKit();
  const t = useHostTranslate(props.host);
  const authorized = () =>
    props.host.permissions.has('connections.use') &&
    props.host.permissions.has('network.connect');
  const activeSource = () =>
    String(props.host.settings.get('source') ?? 'github');
  const defaultLayout = () =>
    props.host.settings.get<string>('default-layout') === 'list'
      ? 'list'
      : 'board';

  return (
    <Panel data-testid="external-taskboard-settings">
      <Panel.Header class="justify-between gap-2">
        <span class="text-sm font-semibold text-ink">
          {t('panel_settings')}
        </span>
        <Badge size="xs" variant={authorized() ? 'success' : 'secondary'}>
          {authorized()
            ? t('settings_connection_ready')
            : t('settings_connection_missing')}
        </Badge>
      </Panel.Header>
      <Panel.Body class="flex flex-col gap-3 p-3 text-xs text-ink-muted">
        <p>{t('help_overview')}</p>
        <Card variant="outlined">
          <Card.Body class="flex flex-col gap-1.5 p-2.5">
            <div class="flex items-center justify-between gap-2">
              <span>{t('settings_active_source')}</span>
              <Badge size="xs" variant="secondary">
                {t(`source_${activeSource()}`)}
              </Badge>
            </div>
            <div class="flex items-center justify-between gap-2">
              <span>{t('settings_default_layout')}</span>
              <Badge size="xs" variant="outline">
                {t(`layout_${defaultLayout()}`)}
              </Badge>
            </div>
          </Card.Body>
        </Card>
      </Panel.Body>
    </Panel>
  );
}
