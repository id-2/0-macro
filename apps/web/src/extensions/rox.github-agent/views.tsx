// SolidJS views for `rox.github-agent` (B04): OAuth/connection readiness banner,
// PR status & checks inspector, DiffView with line-range attach-to-agent action.

import type { ComponentProps } from '@rox-one/extension-sdk';
import { getExtensionUiKit, useHostTranslate } from '@rox-one/extension-sdk/ui';
import {
  createEffect,
  createMemo,
  createResource,
  createSignal,
  For,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import {
  attachDiffFragment,
  type CachedGithubItem,
  getAllowedRepos,
  getConnectionReadiness,
  loadAllowedItems,
  revokeRepositoryCache,
  safeHttpsUrl,
  summarizeChecks,
} from './model';

const listeners = new Set<() => void>();
export const subscribeGithubRefresh = (fn: () => void) => {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
};
export const notifyGithubRefresh = () => {
  for (const fn of listeners) fn();
};
export const clearGithubListeners = () => {
  listeners.clear();
};
export const githubListenerCount = () => listeners.size;

function itemKey(item: CachedGithubItem): string {
  return `${item.repo}#${item.number}`;
}

function checkBadgeVariant(
  overall: 'passing' | 'failing' | 'pending' | 'none'
): 'success' | 'accent' | 'secondary' | 'outline' {
  switch (overall) {
    case 'passing':
      return 'success';
    case 'failing':
      return 'accent';
    case 'pending':
      return 'secondary';
    default:
      return 'outline';
  }
}

export function GithubItemsPanel(props: ComponentProps): JSX.Element {
  const {
    Badge,
    Button,
    Card,
    CountBadge,
    DiffView,
    EmptyStatePanel,
    Input,
    Panel,
    Select,
    SplitPanel,
    Tabs,
    toast,
  } = getExtensionUiKit();
  const t = useHostTranslate(props.host);
  const [query, setQuery] = createSignal('');
  const [kindFilter, setKindFilter] = createSignal<'all' | 'pr' | 'issue'>(
    'all'
  );
  const [selectedKey, setSelectedKey] = createSignal<string | undefined>(
    undefined
  );
  const [diffStyle, setDiffStyle] = createSignal<'unified' | 'split'>(
    'unified'
  );
  const [filePath, setFilePath] = createSignal('');
  const [startLine, setStartLine] = createSignal('1');
  const [endLine, setEndLine] = createSignal('10');
  const [attachStatus, setAttachStatus] = createSignal<string | undefined>(
    undefined
  );
  const [attachError, setAttachError] = createSignal<string | undefined>(
    undefined
  );

  const [items, { refetch }] = createResource(
    () => ({ q: query(), k: kindFilter() }),
    ({ q, k }) => loadAllowedItems(props.host, q, k)
  );
  onCleanup(
    subscribeGithubRefresh(async () => {
      await refetch();
    })
  );

  const readiness = createMemo(() => getConnectionReadiness(props.host));
  const selectedItem = createMemo(() => {
    const list = items() ?? [];
    const current = selectedKey();
    if (!current) return list[0];
    return list.find((row) => itemKey(row) === current) ?? list[0];
  });

  createEffect(() => {
    const item = selectedItem();
    const firstFile = item?.files?.[0]?.path ?? '';
    if (!item?.files?.some((f) => f.path === filePath())) {
      setFilePath(firstFile);
    }
    setAttachStatus(undefined);
    setAttachError(undefined);
  });

  const handleAttachDiff = async () => {
    const item = selectedItem();
    if (!item) return;
    const start = Number.parseInt(startLine(), 10);
    const end = Number.parseInt(endLine(), 10);
    const result = await attachDiffFragment(
      props.host,
      item,
      filePath().trim(),
      start,
      end
    );
    if ('errorKey' in result) {
      const msg = t(result.errorKey);
      setAttachError(msg);
      setAttachStatus(undefined);
      toast.failure(msg);
      return;
    }
    const msg = t('ui_diff_attached', {
      file: filePath().trim(),
      start,
      end,
      repo: item.repo,
      number: item.number,
    });
    setAttachError(undefined);
    setAttachStatus(msg);
    toast.success(msg);
  };

  return (
    <Panel class="h-full min-h-0" data-testid="github-items-panel">
      <Panel.Header class="justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <span class="truncate text-sm font-semibold text-ink">
            {t('panel_items')}
          </span>
          <CountBadge count={items()?.length ?? 0} variant="neutral" />
          <Badge
            size="xs"
            variant={readiness().status === 'ready' ? 'success' : 'secondary'}
            data-testid="github-readiness-badge"
          >
            {readiness().status === 'ready'
              ? t('ui_connection_ready')
              : t('ui_connection_action_needed')}
          </Badge>
        </div>
        <Button
          size="xs"
          variant="ghost"
          onClick={async () => {
            await refetch();
          }}
        >
          {t('ui_refresh')}
        </Button>
      </Panel.Header>

      <Panel.Toolbar class="flex-col items-stretch gap-2">
        <Show when={readiness().status !== 'ready'}>
          <Card variant="filled" data-testid="github-readiness-banner">
            <Card.Body class="flex flex-wrap items-center justify-between gap-2 p-2.5 text-xs">
              <span class="text-ink-muted">
                {readiness().status === 'missing_permissions'
                  ? t('error_permission_denied')
                  : readiness().status === 'missing_connection'
                    ? t('diag_connection_missing')
                    : t('diag_no_repos_allowed')}
              </span>
              <Button
                size="xs"
                variant="secondary"
                onClick={() => {
                  void props.host.ui.open('settings');
                }}
              >
                {t('ui_open_settings')}
              </Button>
            </Card.Body>
          </Card>
        </Show>

        <div class="flex flex-wrap items-center gap-2">
          <div class="min-w-40 flex-1">
            <Input
              type="search"
              size="sm"
              aria-label={t('command_pick_item')}
              placeholder={t('ui_search_placeholder')}
              value={query()}
              onInput={(e: InputEvent & { currentTarget: HTMLInputElement }) =>
                setQuery(e.currentTarget.value)
              }
            />
          </div>
          <Tabs
            size="sm"
            aria-label={t('panel_items')}
            value={kindFilter()}
            options={[
              { value: 'all', label: t('ui_filter_all') },
              { value: 'pr', label: t('ui_filter_prs') },
              { value: 'issue', label: t('ui_filter_issues') },
            ]}
            onChange={(next: 'all' | 'pr' | 'issue') => setKindFilter(next)}
          />
        </div>
      </Panel.Toolbar>

      <Panel.Body class="min-h-0">
        <Show
          when={!readiness().missingRepos}
          fallback={
            <EmptyStatePanel
              centered
              title={t('panel_items')}
              description={t('ui_empty_allowlist')}
            />
          }
        >
          <Show
            when={(items()?.length ?? 0) > 0}
            fallback={
              <EmptyStatePanel
                centered
                title={t('panel_items')}
                description={t('ui_empty_items')}
              />
            }
          >
            <div class="grid h-full min-h-0 grid-cols-1 gap-2 p-2 md:grid-cols-12">
              <ul
                class="flex min-h-0 flex-col gap-1.5 overflow-y-auto md:col-span-5"
                data-testid="github-items-list"
              >
                <For each={items()}>
                  {(item) => {
                    const checks = createMemo(() =>
                      summarizeChecks(item.checks)
                    );
                    const isSelected = () =>
                      selectedItem()
                        ? itemKey(selectedItem() as CachedGithubItem) ===
                          itemKey(item)
                        : false;
                    return (
                      <li>
                        <Card
                          variant={isSelected() ? 'filled' : 'outlined'}
                          class="p-2"
                        >
                          <div class="flex items-start justify-between gap-2">
                            <Button
                              variant="ghost"
                              size="sm"
                              class="h-auto min-w-0 flex-1 justify-start whitespace-normal px-1 py-0.5 text-left"
                              onClick={() => setSelectedKey(itemKey(item))}
                            >
                              <span class="font-mono text-xs text-ink-subtle">
                                {item.repo}#{item.number}
                              </span>
                              <span class="truncate text-sm font-medium text-ink">
                                {item.title}
                              </span>
                            </Button>
                            <Badge size="xs" variant="secondary">
                              {item.state}
                            </Badge>
                          </div>
                          <div class="mt-1.5 flex flex-wrap items-center gap-1.5 px-1">
                            <Badge size="xs" variant="outline">
                              {item.kind}
                            </Badge>
                            <Show when={item.reviewDecision}>
                              {(decision) => (
                                <Badge size="xs" variant="secondary">
                                  {t(`ui_review_${decision()}`)}
                                </Badge>
                              )}
                            </Show>
                            <Show when={checks().total > 0}>
                              <Badge
                                size="xs"
                                variant={checkBadgeVariant(checks().overall)}
                              >
                                {t('ui_checks_summary', {
                                  passed: checks().passed,
                                  total: checks().total,
                                })}
                              </Badge>
                            </Show>
                          </div>
                        </Card>
                      </li>
                    );
                  }}
                </For>
              </ul>

              <div class="min-h-0 md:col-span-7">
                <Show
                  when={selectedItem()}
                  fallback={
                    <EmptyStatePanel
                      centered
                      description={t('ui_diff_select_item')}
                    />
                  }
                >
                  {(item) => {
                    const summary = createMemo(() =>
                      summarizeChecks(item().checks)
                    );
                    const fileOptions = createMemo(() =>
                      (item().files ?? []).map((f) => f.path)
                    );
                    const safeHref = createMemo(() =>
                      safeHttpsUrl(item().htmlUrl)
                    );
                    const diffFiles = createMemo(() =>
                      (item().files ?? []).map((f) => ({
                        path: f.path,
                        previousPath: f.previousPath,
                        kind: f.kind,
                        additions: f.additions,
                        deletions: f.deletions,
                        binary: Boolean(f.binary),
                        patchOmitted: Boolean(f.patchOmitted),
                      }))
                    );
                    return (
                      <SplitPanel.Root
                        class="rounded-xl border border-edge-muted"
                        data-testid="github-item-inspector"
                      >
                        <SplitPanel.Header class="justify-between gap-2">
                          <div class="flex min-w-0 items-center gap-2">
                            <span class="font-mono text-xs text-ink-subtle">
                              {item().repo}#{item().number}
                            </span>
                            <span class="truncate text-sm font-semibold text-ink">
                              {item().title}
                            </span>
                          </div>
                          <Show when={safeHref()}>
                            {(href) => (
                              <a
                                href={href()}
                                target="_blank"
                                rel="noopener noreferrer"
                                class="text-xs font-medium text-link"
                              >
                                {t('ui_open_on_github')}
                              </a>
                            )}
                          </Show>
                        </SplitPanel.Header>

                        <SplitPanel.Body class="flex flex-col gap-3 overflow-y-auto p-3">
                          <Card variant="outlined">
                            <Card.Header class="flex-row items-center justify-between gap-2 p-2.5">
                              <span class="text-xs font-semibold text-ink">
                                {t('ui_checks_title')}
                              </span>
                              <Show when={summary().total > 0}>
                                <Badge
                                  size="xs"
                                  variant={checkBadgeVariant(summary().overall)}
                                >
                                  {t(`ui_checks_${summary().overall}`)}
                                </Badge>
                              </Show>
                            </Card.Header>
                            <Card.Body class="p-2.5 pt-0 text-xs">
                              <Show
                                when={(item().checks?.length ?? 0) > 0}
                                fallback={
                                  <p class="text-ink-subtle">
                                    {t('ui_checks_none')}
                                  </p>
                                }
                              >
                                <ul
                                  class="flex flex-col gap-1"
                                  data-testid="github-checks-list"
                                >
                                  <For each={item().checks}>
                                    {(check) => (
                                      <li class="flex items-center justify-between gap-2 rounded-md border border-edge-muted px-2 py-1">
                                        <span class="truncate text-ink">
                                          {check.name}
                                        </span>
                                        <Badge
                                          size="xs"
                                          variant={
                                            check.conclusion === 'success'
                                              ? 'success'
                                              : check.conclusion === 'failure'
                                                ? 'accent'
                                                : 'secondary'
                                          }
                                        >
                                          {check.conclusion ?? check.status}
                                        </Badge>
                                      </li>
                                    )}
                                  </For>
                                </ul>
                              </Show>
                            </Card.Body>
                          </Card>

                          <Show
                            when={
                              item().kind === 'pr' &&
                              item().patch &&
                              diffFiles().length > 0
                            }
                            fallback={
                              <Card variant="outlined">
                                <Card.Body class="p-2.5 text-xs text-ink-subtle">
                                  {t('ui_diff_empty')}
                                </Card.Body>
                              </Card>
                            }
                          >
                            <div
                              class="flex flex-col gap-2"
                              data-testid="github-diff-section"
                            >
                              <DiffView.Root
                                files={diffFiles()}
                                patch={item().patch ?? ''}
                                diffStyle={diffStyle()}
                              >
                                <div class="flex flex-wrap items-center justify-between gap-2">
                                  <span class="text-xs font-semibold text-ink">
                                    {t('ui_diff_title')}
                                  </span>
                                  <div class="flex items-center gap-1.5">
                                    <DiffView.StyleToggle
                                      value={diffStyle()}
                                      onChange={setDiffStyle}
                                    />
                                    <DiffView.CollapseAll iconOnly />
                                  </div>
                                </div>
                                <div class="mt-2 w-full">
                                  <DiffView.Stack />
                                </div>
                              </DiffView.Root>

                              <Card variant="filled">
                                <Card.Body class="flex flex-wrap items-end gap-2 p-2.5">
                                  <div class="min-w-36 flex-1">
                                    <span class="mb-1 block text-xs text-ink-subtle">
                                      {t('ui_diff_file_label')}
                                    </span>
                                    <Select
                                      options={fileOptions()}
                                      value={filePath()}
                                      onChange={(next: string | null) => {
                                        if (next !== null) setFilePath(next);
                                      }}
                                    >
                                      <Select.Trigger
                                        aria-label={t('ui_diff_file_label')}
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
                                  <div class="w-20">
                                    <span class="mb-1 block text-xs text-ink-subtle">
                                      {t('ui_diff_start_line')}
                                    </span>
                                    <Input
                                      type="number"
                                      size="sm"
                                      min="1"
                                      aria-label={t('ui_diff_start_line')}
                                      data-testid="diff-start-line-input"
                                      value={startLine()}
                                      onInput={(
                                        e: InputEvent & {
                                          currentTarget: HTMLInputElement;
                                        }
                                      ) => setStartLine(e.currentTarget.value)}
                                    />
                                  </div>
                                  <div class="w-20">
                                    <span class="mb-1 block text-xs text-ink-subtle">
                                      {t('ui_diff_end_line')}
                                    </span>
                                    <Input
                                      type="number"
                                      size="sm"
                                      min="1"
                                      aria-label={t('ui_diff_end_line')}
                                      data-testid="diff-end-line-input"
                                      value={endLine()}
                                      onInput={(
                                        e: InputEvent & {
                                          currentTarget: HTMLInputElement;
                                        }
                                      ) => setEndLine(e.currentTarget.value)}
                                    />
                                  </div>
                                  <Button
                                    size="sm"
                                    variant="primary"
                                    data-testid="attach-diff-btn"
                                    onClick={handleAttachDiff}
                                  >
                                    {t('action_attach_selection')}
                                  </Button>
                                </Card.Body>
                              </Card>

                              <Show when={attachStatus()}>
                                {(msg) => (
                                  <p
                                    class="text-xs text-success"
                                    data-testid="diff-attach-status"
                                  >
                                    {msg()}
                                  </p>
                                )}
                              </Show>
                              <Show when={attachError()}>
                                {(msg) => (
                                  <p
                                    class="text-xs text-failure"
                                    data-testid="diff-attach-error"
                                  >
                                    {msg()}
                                  </p>
                                )}
                              </Show>
                            </div>
                          </Show>
                        </SplitPanel.Body>
                      </SplitPanel.Root>
                    );
                  }}
                </Show>
              </div>
            </div>
          </Show>
        </Show>
      </Panel.Body>
    </Panel>
  );
}

export function GithubSettingsPage(props: ComponentProps): JSX.Element {
  const { Badge, Button, Card, EmptyStatePanel, Panel } = getExtensionUiKit();
  const t = useHostTranslate(props.host);
  const allowed = () => getAllowedRepos(props.host);
  const readiness = () => getConnectionReadiness(props.host);

  return (
    <Panel data-testid="github-settings-page">
      <Panel.Header class="justify-between gap-2">
        <span class="text-sm font-semibold text-ink">
          {t('setting_allowed-repos_label')}
        </span>
        <Badge
          size="xs"
          variant={readiness().status === 'ready' ? 'success' : 'secondary'}
        >
          {readiness().status === 'ready'
            ? t('ui_connection_ready')
            : t('ui_connection_action_needed')}
        </Badge>
      </Panel.Header>
      <Panel.Body class="flex flex-col gap-3 p-3">
        <p class="text-xs text-ink-muted">{t('setting_allowed-repos_help')}</p>
        <div class="flex items-center gap-2">
          <Badge size="xs" variant="outline">
            {t('ui_allowed_repos_count', { count: allowed().length })}
          </Badge>
        </div>
        <Show
          when={allowed().length > 0}
          fallback={
            <EmptyStatePanel centered description={t('ui_empty_allowlist')} />
          }
        >
          <ul class="flex flex-col gap-2">
            <For each={allowed()}>
              {(repo) => (
                <li>
                  <Card variant="outlined">
                    <Card.Body class="flex items-center justify-between gap-2 p-2.5">
                      <span class="font-mono text-sm text-ink">{repo}</span>
                      <Button
                        size="xs"
                        variant="danger-ghost"
                        onClick={async () => {
                          await revokeRepositoryCache(props.host, repo);
                          notifyGithubRefresh();
                        }}
                      >
                        {t('ui_revoke_repo')}
                      </Button>
                    </Card.Body>
                  </Card>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </Panel.Body>
    </Panel>
  );
}
