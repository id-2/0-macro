import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  CountBadge,
  Dialog,
  EmptyStatePanel,
  Input,
  Panel,
  Select,
  toast,
  useHostSetting,
  useHostStorage,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import { createMemo, createSignal, For, Show } from 'solid-js';
import {
  ACTIVE_WORKSPACE_KEY,
  dispositionLabelKey,
  filterWorkspaceRepos,
  listWorkspaceGroups,
  planSafeSync,
  type SyncDisposition,
  WORKSPACES_STORAGE_KEY,
  type WorkspaceRepo,
} from './model';

function dispositionVariant(
  disposition: SyncDisposition
): 'success' | 'accent' | 'secondary' | 'outline' {
  switch (disposition) {
    case 'fast_forward':
      return 'success';
    case 'skipped_dirty':
    case 'skipped_diverged':
    case 'blocked_permission':
      return 'accent';
    case 'skipped_detached':
      return 'secondary';
    case 'up_to_date':
      return 'outline';
  }
}

export function WorkspacesPanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const defaultGroup = useHostSetting<string>(
    props.host,
    'default-group',
    'all'
  );
  const skipDirty = useHostSetting<boolean>(
    props.host,
    'skip-dirty-on-sync',
    true
  );
  const reposState = useHostStorage<WorkspaceRepo[]>(
    props.host,
    WORKSPACES_STORAGE_KEY,
    []
  );
  const activeState = useHostStorage<string>(
    props.host,
    ACTIVE_WORKSPACE_KEY,
    ''
  );
  const [group, setGroup] = createSignal(defaultGroup.value() || 'all');
  const [query, setQuery] = createSignal('');
  const [syncOpen, setSyncOpen] = createSignal(false);
  const [busy, setBusy] = createSignal(false);

  const allRepos = () => reposState.value() ?? [];
  const groups = createMemo(() => listWorkspaceGroups(allRepos()));
  const groupOptions = createMemo(() =>
    groups().map((item) => ({
      value: item,
      label: item === 'all' ? t('label_group_all') : item,
    }))
  );
  const visibleRepos = createMemo(() =>
    filterWorkspaceRepos(allRepos(), group(), query())
  );
  const canLaunch = () => props.host.permissions.has('process.launch');
  const syncPlan = createMemo(() =>
    planSafeSync(visibleRepos(), {
      skipDirty: skipDirty.value(),
      canLaunch: canLaunch(),
    })
  );
  const fastForwardCount = createMemo(
    () => syncPlan().filter((row) => row.disposition === 'fast_forward').length
  );

  const handleSwitch = async (repo: WorkspaceRepo) => {
    setBusy(true);
    try {
      await activeState.set(repo.id);
      toast.success(t('toast_switched', { name: repo.name }));
    } catch {
      toast.failure(t('error_sync_failed'));
    } finally {
      setBusy(false);
    }
  };

  const handleApplySync = async () => {
    setBusy(true);
    try {
      await props.host.storage.set('workspaces/last-sync-plan', {
        requestedAt: Date.now(),
        rows: syncPlan(),
      });
      toast.success(t('toast_sync_applied', { count: fastForwardCount() }));
      setSyncOpen(false);
    } catch {
      toast.failure(t('error_sync_failed'));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Panel data-testid="workspaces-panel" aria-label={t('panel_workspaces')}>
      <Panel.Header class="justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <h3 class="truncate text-sm font-medium text-ink">
            {t('panel_workspaces')}
          </h3>
          <CountBadge count={visibleRepos().length} variant="neutral" />
        </div>
        <div class="flex items-center gap-1.5">
          <Button
            type="button"
            variant="ghost"
            size="xs"
            disabled={reposState.loading() || busy()}
            onClick={() => {
              void reposState.reload();
            }}
          >
            {t('action_refresh')}
          </Button>
          <Button
            type="button"
            variant="secondary"
            size="xs"
            disabled={visibleRepos().length === 0 || busy()}
            data-testid="workspaces-preview-sync"
            onClick={() => setSyncOpen(true)}
          >
            {t('action_preview_sync')}
          </Button>
        </div>
      </Panel.Header>

      <Panel.Toolbar class="flex-wrap gap-2">
        <div class="min-w-44 flex-1">
          <Input
            type="search"
            size="sm"
            aria-label={t('label_search')}
            placeholder={t('label_search_placeholder')}
            value={query()}
            onInput={(e: InputEvent & { currentTarget: HTMLInputElement }) =>
              setQuery(e.currentTarget.value)
            }
          />
        </div>
        <div class="w-44">
          <Select
            aria-label={t('label_group_select')}
            options={groupOptions()}
            value={
              groupOptions().find((opt) => opt.value === group()) ??
              groupOptions()[0]
            }
            onChange={(opt: { value: string; label: string } | null) => {
              if (opt) setGroup(opt.value);
            }}
          />
        </div>
      </Panel.Toolbar>

      <Panel.Body scroll class="flex flex-col gap-2 p-3">
        <Show
          when={visibleRepos().length > 0}
          fallback={
            <EmptyStatePanel
              centered
              title={t('label_empty_title')}
              description={t('label_empty_description')}
            />
          }
        >
          <For each={visibleRepos()}>
            {(repo) => (
              <Card
                variant="outlined"
                data-testid={`workspace-repo-${repo.id}`}
              >
                <Card.Header class="flex-row items-center justify-between gap-2">
                  <div class="flex min-w-0 items-center gap-2">
                    <Card.Title class="truncate text-xs font-medium text-ink">
                      {repo.name}
                    </Card.Title>
                    <Badge size="xs" variant="outline">
                      {repo.group}
                    </Badge>
                    <Show when={activeState.value() === repo.id}>
                      <Badge size="xs" variant="success">
                        {t('label_active')}
                      </Badge>
                    </Show>
                  </div>
                  <Button
                    type="button"
                    variant="secondary"
                    size="xs"
                    disabled={busy() || activeState.value() === repo.id}
                    onClick={() => {
                      void handleSwitch(repo);
                    }}
                  >
                    {t('action_switch')}
                  </Button>
                </Card.Header>
                <Card.Body class="flex flex-wrap items-center justify-between gap-2 pt-0 text-xs">
                  <span class="truncate font-mono text-ink-muted">
                    {repo.path}
                  </span>
                  <div class="flex flex-wrap items-center gap-1">
                    <Badge size="xs" variant="secondary">
                      {repo.detached ? t('label_detached') : repo.branch}
                    </Badge>
                    <Badge
                      size="xs"
                      variant={repo.dirty ? 'accent' : 'success'}
                    >
                      {repo.dirty ? t('label_dirty') : t('label_clean')}
                    </Badge>
                    <Show when={repo.ahead > 0}>
                      <Badge size="xs" variant="outline">
                        {t('label_ahead', { count: repo.ahead })}
                      </Badge>
                    </Show>
                    <Show when={repo.behind > 0}>
                      <Badge size="xs" variant="outline">
                        {t('label_behind', { count: repo.behind })}
                      </Badge>
                    </Show>
                  </div>
                </Card.Body>
              </Card>
            )}
          </For>
        </Show>
      </Panel.Body>

      <Dialog
        open={syncOpen()}
        onOpenChange={(open: boolean) => setSyncOpen(open)}
        aria-label={t('dialog_sync_title')}
      >
        <Panel>
          <Panel.Header class="flex-col items-start gap-1 py-3">
            <Dialog.Title class="text-sm font-semibold text-ink">
              {t('dialog_sync_title')}
            </Dialog.Title>
            <Dialog.Description class="text-xs text-ink-muted">
              {t('dialog_sync_description')}
            </Dialog.Description>
          </Panel.Header>
          <Panel.Body class="flex flex-col gap-2 p-4">
            <For each={syncPlan()}>
              {(row) => (
                <div
                  class="flex items-center justify-between gap-2 rounded-md border border-edge-muted px-2 py-1.5 text-xs"
                  data-testid={`sync-preview-${row.repoId}`}
                >
                  <div class="min-w-0">
                    <span class="font-medium text-ink">{row.name}</span>
                    <span class="ml-2 font-mono text-ink-subtle">
                      {row.branch}
                    </span>
                  </div>
                  <Badge
                    size="xs"
                    variant={dispositionVariant(row.disposition)}
                  >
                    {t(dispositionLabelKey(row.disposition))}
                  </Badge>
                </div>
              )}
            </For>
          </Panel.Body>
          <Dialog.Footer class="justify-end gap-2">
            <Button
              type="button"
              variant="ghost"
              size="sm"
              disabled={busy()}
              onClick={() => setSyncOpen(false)}
            >
              {t('action_cancel')}
            </Button>
            <Button
              type="button"
              variant="primary"
              size="sm"
              disabled={!canLaunch() || fastForwardCount() === 0 || busy()}
              onClick={() => {
                void handleApplySync();
              }}
            >
              {t('action_apply_sync')}
            </Button>
          </Dialog.Footer>
        </Panel>
      </Dialog>
    </Panel>
  );
}
