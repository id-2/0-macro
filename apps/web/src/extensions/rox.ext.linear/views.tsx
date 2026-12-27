// SolidJS views for `rox.ext.linear` (D17 + cycle/issue/view browser and editor).

import type { ChatCardProps, ComponentProps } from '@rox-one/extension-sdk';
import { getExtensionUiKit, useHostTranslate } from '@rox-one/extension-sdk/ui';
import {
  createEffect,
  createMemo,
  createResource,
  createSignal,
  For,
  onCleanup,
  Show,
} from 'solid-js';
import {
  addCachedIssueComment,
  collectLinearFacets,
  extractIssueData,
  filterLinearIssues,
  type LinearIssueData,
  type LinearViewData,
  loadLinearWorkspace,
  safeHttpsUrl,
  updateCachedIssue,
} from './model';

const ALL_VALUE = '__all__';
const listeners = new Set<() => void>();

export const subscribeLinearRefresh = (fn: () => void) => {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
};
export const notifyLinearRefresh = () => {
  for (const fn of listeners) fn();
};
export const clearLinearListeners = () => {
  listeners.clear();
};
export const linearListenerCount = () => listeners.size;

export function LinearIssueCard(props: ChatCardProps) {
  const { Badge, Card } = getExtensionUiKit();
  const t = useHostTranslate(props.host);
  const issue = () => extractIssueData(props.result);

  return (
    <Card
      variant="outlined"
      data-extension="rox.ext.linear"
      data-card="issue"
      class="p-3"
    >
      <Show when={issue()} fallback={<p>{t('error_issue_not_found')}</p>}>
        {(item) => (
          <div class="flex flex-col gap-2">
            <header class="flex items-center gap-2">
              <strong class="font-mono text-xs text-ink-subtle">
                {item().key}
              </strong>
              <span class="truncate text-sm font-medium text-ink">
                {item().title}
              </span>
            </header>
            <dl class="flex flex-wrap items-center gap-3 text-xs">
              <Show when={item().state}>
                {(state) => (
                  <div class="flex items-center gap-1">
                    <dt class="text-ink-subtle">{t('field_state')}</dt>
                    <dd>
                      <Badge size="xs" variant="secondary">
                        {state()}
                      </Badge>
                    </dd>
                  </div>
                )}
              </Show>
              <Show when={item().assignee}>
                {(assignee) => (
                  <div class="flex items-center gap-1">
                    <dt class="text-ink-subtle">{t('field_assignee')}</dt>
                    <dd class="text-ink">{assignee()}</dd>
                  </div>
                )}
              </Show>
              <Show when={item().priority}>
                {(priority) => (
                  <div class="flex items-center gap-1">
                    <dt class="text-ink-subtle">{t('field_priority')}</dt>
                    <dd class="text-ink">{priority()}</dd>
                  </div>
                )}
              </Show>
            </dl>
            <Show when={(item().labels ?? []).length > 0}>
              <ul class="flex flex-wrap gap-1">
                <For each={item().labels ?? []}>
                  {(label) => (
                    <li>
                      <Badge size="xs" variant="outline">
                        {label}
                      </Badge>
                    </li>
                  )}
                </For>
              </ul>
            </Show>
            <Show when={item().url}>
              {(href) => (
                <a
                  href={href()}
                  rel="noopener noreferrer"
                  target="_blank"
                  class="text-xs font-medium text-link"
                >
                  {t('action_open_in_linear')}
                </a>
              )}
            </Show>
          </div>
        )}
      </Show>
    </Card>
  );
}

type BrowserTab = 'issues' | 'cycles' | 'views' | 'projects';

export function LinearBrowserPanel(props: ComponentProps) {
  const {
    Badge,
    Button,
    Card,
    CountBadge,
    EmptyStatePanel,
    Input,
    Panel,
    Select,
    SplitPanel,
    Tabs,
    TextField,
    toast,
  } = getExtensionUiKit();
  const t = useHostTranslate(props.host);
  const [tab, setTab] = createSignal<BrowserTab>('issues');
  const [query, setQuery] = createSignal('');
  const [stateFilter, setStateFilter] = createSignal('');
  const [assigneeFilter, setAssigneeFilter] = createSignal('');
  const [cycleFilter, setCycleFilter] = createSignal('');
  const [selectedKey, setSelectedKey] = createSignal<string | undefined>(
    undefined
  );
  const [editState, setEditState] = createSignal('');
  const [editAssignee, setEditAssignee] = createSignal('');
  const [commentDraft, setCommentDraft] = createSignal('');
  const [connected, setConnected] = createSignal(
    props.host.permissions.has('connections.use')
  );

  const [workspace, { refetch }] = createResource(connected, (ok) =>
    ok
      ? loadLinearWorkspace(props.host)
      : Promise.resolve({ issues: [], cycles: [], views: [], projects: [] })
  );

  onCleanup(
    props.host.permissions.onChange(() => {
      const hasConn = props.host.permissions.has('connections.use');
      setConnected(hasConn);
      if (!hasConn) {
        setSelectedKey(undefined);
        setCommentDraft('');
      }
    })
  );
  onCleanup(
    subscribeLinearRefresh(async () => {
      await refetch();
    })
  );

  const allIssues = createMemo(() => workspace()?.issues ?? []);
  const facets = createMemo(() => collectLinearFacets(allIssues()));
  const filteredIssues = createMemo(() =>
    filterLinearIssues(allIssues(), {
      query: query(),
      state: stateFilter(),
      assignee: assigneeFilter(),
      cycleId: cycleFilter(),
    })
  );
  const selectedIssue = createMemo<LinearIssueData | undefined>(() => {
    const key = selectedKey();
    if (!key) return filteredIssues()[0];
    return allIssues().find((item) => item.key === key) ?? filteredIssues()[0];
  });

  createEffect(() => {
    const current = selectedIssue();
    setEditState(current?.state ?? 'Todo');
    setEditAssignee(current?.assignee ?? '');
    setCommentDraft('');
  });

  const hasFilters = () =>
    Boolean(
      query().trim() || stateFilter() || assigneeFilter() || cycleFilter()
    );

  const clearFilters = () => {
    setQuery('');
    setStateFilter('');
    setAssigneeFilter('');
    setCycleFilter('');
  };

  const applyView = (view: LinearViewData) => {
    setQuery(view.query ?? '');
    setStateFilter(view.state ?? '');
    setAssigneeFilter(view.assignee ?? '');
    setCycleFilter(view.cycleId ?? '');
    setTab('issues');
  };

  const handleSaveChanges = async () => {
    const item = selectedIssue();
    if (!item) return;
    await updateCachedIssue(props.host, item.key, {
      state: editState() || undefined,
      assignee: editAssignee().trim() || undefined,
    });
    await refetch();
    toast.success(t('detail_saved'));
  };

  const handleAddComment = async () => {
    const item = selectedIssue();
    const body = commentDraft().trim();
    if (!item || !body) return;
    await addCachedIssueComment(props.host, item.key, body);
    setCommentDraft('');
    await refetch();
    toast.success(t('detail_comment_added'));
  };

  const stateFilterOptions = createMemo(() => [
    { value: ALL_VALUE, label: t('filter_state_all') },
    ...facets().states.map((s) => ({ value: s, label: s })),
  ]);
  const assigneeFilterOptions = createMemo(() => [
    { value: ALL_VALUE, label: t('filter_assignee_all') },
    ...facets().assignees.map((a) => ({ value: a, label: a })),
  ]);
  const cycleFilterOptions = createMemo(() => [
    { value: ALL_VALUE, label: t('filter_cycle_all') },
    ...(workspace()?.cycles ?? []).map((c) => ({ value: c.id, label: c.name })),
  ]);

  return (
    <Panel class="h-full min-h-0" data-testid="linear-browser-panel">
      <Panel.Header class="justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <span class="truncate text-sm font-semibold text-ink">
            {t('panel_browser')}
          </span>
          <CountBadge count={filteredIssues().length} variant="neutral" />
          <Badge size="xs" variant={connected() ? 'success' : 'secondary'}>
            {connected() ? t('status_connected') : t('error_consent_revoked')}
          </Badge>
        </div>
        <Tabs
          size="sm"
          aria-label={t('panel_browser')}
          value={tab()}
          options={[
            {
              value: 'issues',
              label: t('tab_issues'),
              count: allIssues().length,
            },
            {
              value: 'cycles',
              label: t('tab_cycles'),
              count: workspace()?.cycles.length ?? 0,
            },
            {
              value: 'views',
              label: t('tab_views'),
              count: workspace()?.views.length ?? 0,
            },
            {
              value: 'projects',
              label: t('tab_projects'),
              count: workspace()?.projects.length ?? 0,
            },
          ]}
          onChange={(next: BrowserTab) => setTab(next)}
        />
      </Panel.Header>

      <Show
        when={connected()}
        fallback={
          <Panel.Body>
            <EmptyStatePanel
              centered
              title={t('card_name')}
              description={t('error_consent_revoked')}
            />
          </Panel.Body>
        }
      >
        <Show when={tab() === 'issues'}>
          <Panel.Toolbar class="flex flex-wrap items-center gap-2">
            <div class="min-w-40 flex-1">
              <Input
                type="search"
                size="sm"
                aria-label={t('filter_search_placeholder')}
                placeholder={t('filter_search_placeholder')}
                data-testid="linear-search-input"
                value={query()}
                onInput={(
                  e: InputEvent & { currentTarget: HTMLInputElement }
                ) => setQuery(e.currentTarget.value)}
              />
            </div>
            <div class="w-36">
              <Select
                options={stateFilterOptions()}
                optionValue="value"
                optionTextValue="label"
                value={
                  stateFilterOptions().find(
                    (o) => o.value === (stateFilter() || ALL_VALUE)
                  ) ?? stateFilterOptions()[0]
                }
                onChange={(opt: { value: string; label: string } | null) => {
                  if (!opt) return;
                  setStateFilter(opt.value === ALL_VALUE ? '' : opt.value);
                }}
              >
                <Select.Trigger aria-label={t('field_state')}>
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
                options={assigneeFilterOptions()}
                optionValue="value"
                optionTextValue="label"
                value={
                  assigneeFilterOptions().find(
                    (o) => o.value === (assigneeFilter() || ALL_VALUE)
                  ) ?? assigneeFilterOptions()[0]
                }
                onChange={(opt: { value: string; label: string } | null) => {
                  if (!opt) return;
                  setAssigneeFilter(opt.value === ALL_VALUE ? '' : opt.value);
                }}
              >
                <Select.Trigger aria-label={t('field_assignee')}>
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
                options={cycleFilterOptions()}
                optionValue="value"
                optionTextValue="label"
                value={
                  cycleFilterOptions().find(
                    (o) => o.value === (cycleFilter() || ALL_VALUE)
                  ) ?? cycleFilterOptions()[0]
                }
                onChange={(opt: { value: string; label: string } | null) => {
                  if (!opt) return;
                  setCycleFilter(opt.value === ALL_VALUE ? '' : opt.value);
                }}
              >
                <Select.Trigger aria-label={t('tab_cycles')}>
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
        </Show>

        <Panel.Body class="min-h-0">
          <Show when={tab() === 'issues'}>
            <Show
              when={filteredIssues().length > 0}
              fallback={
                <EmptyStatePanel
                  centered
                  description={t('detail_empty_issues')}
                />
              }
            >
              <div class="grid h-full min-h-0 grid-cols-1 gap-2 p-2 md:grid-cols-12">
                <ul
                  class="flex min-h-0 flex-col gap-1.5 overflow-y-auto md:col-span-5"
                  data-testid="linear-issues-list"
                >
                  <For each={filteredIssues()}>
                    {(item) => (
                      <li>
                        <Card
                          variant={
                            selectedIssue()?.key === item.key
                              ? 'filled'
                              : 'outlined'
                          }
                          class="p-2"
                        >
                          <div class="flex items-start justify-between gap-2">
                            <Button
                              variant="ghost"
                              size="sm"
                              class="h-auto min-w-0 flex-1 justify-start whitespace-normal px-1 py-0.5 text-left"
                              onClick={() => setSelectedKey(item.key)}
                            >
                              <span class="font-mono text-xs text-ink-subtle">
                                {item.key}
                              </span>
                              <span class="truncate text-sm font-medium text-ink">
                                {item.title}
                              </span>
                            </Button>
                            <Show when={item.state}>
                              {(s) => (
                                <Badge size="xs" variant="secondary">
                                  {s()}
                                </Badge>
                              )}
                            </Show>
                          </div>
                          <Show when={item.assignee}>
                            {(a) => (
                              <span class="mt-1 block px-1 text-xs text-ink-muted">
                                {a()}
                              </span>
                            )}
                          </Show>
                        </Card>
                      </li>
                    )}
                  </For>
                </ul>

                <div class="min-h-0 md:col-span-7">
                  <Show
                    when={selectedIssue()}
                    fallback={
                      <EmptyStatePanel
                        centered
                        description={t('detail_select_issue')}
                      />
                    }
                  >
                    {(item) => {
                      const safeHref = () => safeHttpsUrl(item().url);
                      return (
                        <SplitPanel.Root
                          class="rounded-xl border border-edge-muted"
                          data-testid="linear-issue-detail"
                        >
                          <SplitPanel.Header class="justify-between gap-2">
                            <div class="flex min-w-0 items-center gap-2">
                              <span class="font-mono text-xs text-ink-subtle">
                                {item().key}
                              </span>
                              <span class="truncate text-sm font-semibold text-ink">
                                {item().title}
                              </span>
                            </div>
                            <Show when={safeHref()}>
                              {(href) => (
                                <a
                                  href={href()}
                                  rel="noopener noreferrer"
                                  target="_blank"
                                  class="text-xs font-medium text-link"
                                >
                                  {t('action_open_in_linear')}
                                </a>
                              )}
                            </Show>
                          </SplitPanel.Header>

                          <SplitPanel.Body class="flex flex-col gap-3 overflow-y-auto p-3">
                            <Card variant="outlined">
                              <Card.Body class="grid grid-cols-1 gap-2 p-2.5 sm:grid-cols-2">
                                <div>
                                  <span class="mb-1 block text-xs text-ink-subtle">
                                    {t('detail_state_label')}
                                  </span>
                                  <Select
                                    options={facets().states}
                                    value={editState()}
                                    onChange={(next: string | null) => {
                                      if (next !== null) setEditState(next);
                                    }}
                                  >
                                    <Select.Trigger
                                      aria-label={t('detail_state_label')}
                                    >
                                      <Select.Value<string>>
                                        {(state: {
                                          selectedOption?: () =>
                                            | string
                                            | undefined;
                                        }) => state?.selectedOption?.() ?? ''}
                                      </Select.Value>
                                      <Select.Icon />
                                    </Select.Trigger>
                                    <Select.Content>
                                      <Select.Listbox />
                                    </Select.Content>
                                  </Select>
                                </div>
                                <div>
                                  <span class="mb-1 block text-xs text-ink-subtle">
                                    {t('detail_assignee_label')}
                                  </span>
                                  <Input
                                    size="sm"
                                    aria-label={t('detail_assignee_label')}
                                    data-testid="linear-detail-assignee-input"
                                    value={editAssignee()}
                                    onInput={(
                                      e: InputEvent & {
                                        currentTarget: HTMLInputElement;
                                      }
                                    ) => setEditAssignee(e.currentTarget.value)}
                                  />
                                </div>
                                <div class="sm:col-span-2">
                                  <Button
                                    size="sm"
                                    variant="primary"
                                    data-testid="linear-save-issue-btn"
                                    onClick={handleSaveChanges}
                                  >
                                    {t('detail_save_changes')}
                                  </Button>
                                </div>
                              </Card.Body>
                            </Card>

                            <Card variant="outlined">
                              <Card.Header class="p-2.5 pb-1">
                                <span class="text-xs font-semibold text-ink">
                                  {t('detail_comments_title')}
                                </span>
                              </Card.Header>
                              <Card.Body class="flex flex-col gap-2 p-2.5 pt-1">
                                <Show
                                  when={(item().comments?.length ?? 0) > 0}
                                  fallback={
                                    <p class="text-xs text-ink-subtle">
                                      {t('detail_no_comments')}
                                    </p>
                                  }
                                >
                                  <ul
                                    class="flex flex-col gap-1.5"
                                    data-testid="linear-comments-list"
                                  >
                                    <For each={item().comments}>
                                      {(comment) => (
                                        <li class="rounded-md border border-edge-muted bg-inset p-2 text-xs text-ink">
                                          <p>{comment.body}</p>
                                        </li>
                                      )}
                                    </For>
                                  </ul>
                                </Show>

                                <TextField
                                  value={commentDraft()}
                                  onChange={(next: string) =>
                                    setCommentDraft(next)
                                  }
                                >
                                  <TextField.TextArea
                                    placeholder={t(
                                      'detail_comment_placeholder'
                                    )}
                                    aria-label={t('detail_comment_placeholder')}
                                    data-testid="linear-comment-input"
                                  />
                                </TextField>
                                <div class="flex justify-end">
                                  <Button
                                    size="sm"
                                    variant="secondary"
                                    data-testid="linear-add-comment-btn"
                                    disabled={!commentDraft().trim()}
                                    onClick={handleAddComment}
                                  >
                                    {t('detail_comment_submit')}
                                  </Button>
                                </div>
                              </Card.Body>
                            </Card>
                          </SplitPanel.Body>
                        </SplitPanel.Root>
                      );
                    }}
                  </Show>
                </div>
              </div>
            </Show>
          </Show>

          <Show when={tab() === 'cycles'}>
            <Show
              when={(workspace()?.cycles.length ?? 0) > 0}
              fallback={
                <EmptyStatePanel
                  centered
                  description={t('detail_empty_cycles')}
                />
              }
            >
              <ul
                class="flex flex-col gap-2 p-2"
                data-testid="linear-cycles-list"
              >
                <For each={workspace()?.cycles}>
                  {(cycle) => (
                    <li>
                      <Card variant="outlined">
                        <Card.Body class="flex items-center justify-between gap-2 p-3">
                          <div class="flex flex-col gap-0.5">
                            <span class="text-sm font-medium text-ink">
                              {cycle.name}
                            </span>
                            <Show when={cycle.startsAt || cycle.endsAt}>
                              <span class="text-xs text-ink-subtle">
                                {cycle.startsAt ?? ''} - {cycle.endsAt ?? ''}
                              </span>
                            </Show>
                          </div>
                          <Button
                            size="xs"
                            variant="secondary"
                            onClick={() => {
                              setCycleFilter(cycle.id);
                              setTab('issues');
                            }}
                          >
                            {t('detail_open_cycle')}
                          </Button>
                        </Card.Body>
                      </Card>
                    </li>
                  )}
                </For>
              </ul>
            </Show>
          </Show>

          <Show when={tab() === 'views'}>
            <Show
              when={(workspace()?.views.length ?? 0) > 0}
              fallback={
                <EmptyStatePanel
                  centered
                  description={t('detail_empty_views')}
                />
              }
            >
              <ul
                class="flex flex-col gap-2 p-2"
                data-testid="linear-views-list"
              >
                <For each={workspace()?.views}>
                  {(view) => (
                    <li>
                      <Card variant="outlined">
                        <Card.Body class="flex items-center justify-between gap-2 p-3">
                          <span class="text-sm font-medium text-ink">
                            {view.name}
                          </span>
                          <Button
                            size="xs"
                            variant="secondary"
                            onClick={() => applyView(view)}
                          >
                            {t('detail_run_view')}
                          </Button>
                        </Card.Body>
                      </Card>
                    </li>
                  )}
                </For>
              </ul>
            </Show>
          </Show>

          <Show when={tab() === 'projects'}>
            <Show
              when={(workspace()?.projects.length ?? 0) > 0}
              fallback={
                <EmptyStatePanel
                  centered
                  description={t('detail_empty_projects')}
                />
              }
            >
              <ul
                class="flex flex-col gap-2 p-2"
                data-testid="linear-projects-list"
              >
                <For each={workspace()?.projects}>
                  {(project) => (
                    <li>
                      <Card variant="outlined">
                        <Card.Body class="flex items-center justify-between gap-2 p-3">
                          <div class="flex items-center gap-2">
                            <span class="text-sm font-medium text-ink">
                              {project.name}
                            </span>
                            <Show when={project.state}>
                              {(s) => (
                                <Badge size="xs" variant="secondary">
                                  {s()}
                                </Badge>
                              )}
                            </Show>
                          </div>
                          <Show when={safeHttpsUrl(project.url)}>
                            {(href) => (
                              <a
                                href={href()}
                                rel="noopener noreferrer"
                                target="_blank"
                                class="text-xs font-medium text-link"
                              >
                                {t('action_open_in_linear')}
                              </a>
                            )}
                          </Show>
                        </Card.Body>
                      </Card>
                    </li>
                  )}
                </For>
              </ul>
            </Show>
          </Show>
        </Panel.Body>
      </Show>
    </Panel>
  );
}

export function LinearSettingsPage(props: ComponentProps) {
  const { Badge, Panel } = getExtensionUiKit();
  const t = useHostTranslate(props.host);
  const hasAccess = () => props.host.permissions.has('connections.use');
  const fields = () =>
    String(props.host.settings.get('issue-card-fields') ?? 'state,assignee');

  return (
    <Panel data-extension="rox.ext.linear">
      <Panel.Header class="justify-between gap-2">
        <span class="text-sm font-semibold text-ink">
          {t('page_settings_title')}
        </span>
        <Badge size="xs" variant={hasAccess() ? 'success' : 'secondary'}>
          {hasAccess() ? t('status_connected') : t('error_consent_revoked')}
        </Badge>
      </Panel.Header>
      <Panel.Body class="flex flex-col gap-2 p-3 text-xs text-ink-muted">
        <p>{t('card_description')}</p>
        <p>
          {t('setting_issue_card_fields_label')}: {fields()}
        </p>
        <p>{t('help_overview')}</p>
      </Panel.Body>
    </Panel>
  );
}
