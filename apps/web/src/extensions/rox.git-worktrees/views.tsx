import type { ChatCardProps, ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  ConfirmDialog,
  Dialog,
  EmptyStatePanel,
  Input,
  Panel,
  ToggleSwitch,
  toast,
  useHostData,
  useHostSetting,
  useHostStorage,
  useHostTranslate,
  useTargetObject,
} from '@rox-one/extension-sdk/ui';
import { createSignal, For, Show } from 'solid-js';
import {
  addWorktreeToPool,
  isValidBaseRef,
  isValidWorktreeSlug,
  pruneWorktreeFromPool,
  switchActiveWorktree,
  WORKTREE_POOL_KEY,
  type WorktreeCardData,
  type WorktreePoolEntry,
  type WorktreePoolStatus,
} from './model';

function statusBadgeVariant(
  status: WorktreePoolStatus
): 'success' | 'accent' | 'secondary' | 'outline' {
  switch (status) {
    case 'active':
      return 'success';
    case 'warm':
      return 'accent';
    case 'dirty':
      return 'secondary';
    case 'prunable':
      return 'outline';
  }
}

export function WorktreeResultCard(props: ChatCardProps<WorktreeCardData>) {
  const t = useHostTranslate(props.host);
  const data = () => props.result;
  return (
    <Card variant="outlined" aria-label={t('card_worktree_result')}>
      <Card.Header class="flex-row items-center justify-between gap-2">
        <Card.Title>
          {data().created
            ? t('badge_worktree_created')
            : t('badge_worktree_entered')}
        </Card.Title>
        <Badge variant={data().created ? 'success' : 'accent'} size="sm">
          {data().created
            ? t('badge_worktree_created')
            : t('badge_worktree_entered')}
        </Badge>
      </Card.Header>
      <Card.Body>
        <dl class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-xs">
          <dt class="text-ink-muted">{t('label_path')}</dt>
          <dd class="truncate font-mono text-ink">{data().path}</dd>
          <Show when={data().branch}>
            {(branch) => (
              <>
                <dt class="text-ink-muted">{t('label_branch')}</dt>
                <dd class="truncate font-mono text-ink">{branch()}</dd>
              </>
            )}
          </Show>
          <Show when={data().baseCommit}>
            {(commit) => (
              <>
                <dt class="text-ink-muted">{t('label_base_commit')}</dt>
                <dd class="truncate font-mono text-ink">{commit()}</dd>
              </>
            )}
          </Show>
        </dl>
      </Card.Body>
    </Card>
  );
}

export function WorktreePoolPanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const target = useTargetObject(() => props.target);
  const directory = useHostSetting<string>(
    props.host,
    'directory',
    '.agents/worktrees'
  );
  const poolState = useHostStorage<WorktreePoolEntry[]>(
    props.host,
    WORKTREE_POOL_KEY,
    []
  );
  const sessionState = useHostData(
    props.host,
    async (host) => {
      const id = target.id();
      if (!id || target.type() !== 'agent-session') return undefined;
      if (!host.permissions.has('sessions.read')) return undefined;
      try {
        return await host.data.sessions.get(id);
      } catch {
        return undefined;
      }
    },
    () => target.id()
  );

  const [createOpen, setCreateOpen] = createSignal(false);
  const [nameInput, setNameInput] = createSignal('');
  const [baseRefInput, setBaseRefInput] = createSignal('HEAD');
  const [createError, setCreateError] = createSignal<string | null>(null);
  const [pendingPrune, setPendingPrune] =
    createSignal<WorktreePoolEntry | null>(null);
  const [busy, setBusy] = createSignal(false);

  const pool = () => poolState.value() ?? [];
  const hasLaunch = () => props.host.permissions.has('process.launch');
  const hasWrite = () => props.host.permissions.has('files.write');
  const canMutate = () => hasLaunch() && hasWrite();
  const currentSessionId = () =>
    sessionState.data()?.ref.id ?? target.id() ?? 'default';

  const statusLabel = (status: WorktreePoolStatus): string => {
    switch (status) {
      case 'active':
        return t('badge_status_active');
      case 'warm':
        return t('badge_status_warm');
      case 'dirty':
        return t('badge_status_dirty');
      case 'prunable':
        return t('badge_status_prunable');
    }
  };

  const resetCreateForm = () => {
    setNameInput('');
    setBaseRefInput('HEAD');
    setCreateError(null);
  };

  const handleCreate = async () => {
    const slug = nameInput().trim();
    const baseRef = baseRefInput().trim() || 'HEAD';
    if (!isValidWorktreeSlug(slug)) {
      setCreateError(t('error_invalid_slug'));
      return;
    }
    if (!isValidBaseRef(baseRef)) {
      setCreateError(t('error_invalid_base_ref'));
      return;
    }
    if (pool().some((entry) => entry.name === slug)) {
      setCreateError(t('error_already_exists'));
      return;
    }
    setCreateError(null);
    setBusy(true);
    try {
      const nextEntry: WorktreePoolEntry = {
        name: slug,
        path: `${directory.value()}/${slug}`,
        head: baseRef,
        branch: slug,
        baseRef,
        repositoryRoot: '.',
        status: 'warm',
        createdAtMs: Date.now(),
      };
      const nextPool = addWorktreeToPool(pool(), nextEntry);
      await poolState.set(nextPool);
      toast.success(t('toast_worktree_created', { name: slug }));
      setCreateOpen(false);
      resetCreateForm();
    } catch {
      setCreateError(t('error_command_failed'));
    } finally {
      setBusy(false);
    }
  };

  const handleSwitch = async (entry: WorktreePoolEntry) => {
    setBusy(true);
    try {
      const nextPool = switchActiveWorktree(
        pool(),
        entry.name,
        currentSessionId()
      );
      await poolState.set(nextPool);
      toast.success(t('toast_worktree_switched', { name: entry.name }));
    } catch {
      toast.failure(t('error_command_failed'));
    } finally {
      setBusy(false);
    }
  };

  const handleConfirmPrune = async () => {
    const targetEntry = pendingPrune();
    if (!targetEntry) return;
    const outcome = pruneWorktreeFromPool(pool(), targetEntry.name);
    if (!outcome.ok) {
      toast.failure(t(outcome.errorKey));
      setPendingPrune(null);
      return;
    }
    setBusy(true);
    try {
      await poolState.set(outcome.pool);
      toast.success(t('toast_worktree_pruned', { name: targetEntry.name }));
    } catch {
      toast.failure(t('error_command_failed'));
    } finally {
      setBusy(false);
      setPendingPrune(null);
    }
  };

  return (
    <Panel aria-label={t('panel_worktree_pool')}>
      <Panel.Header class="justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <h3 class="truncate text-sm font-medium text-ink">
            {t('panel_worktree_pool')}
          </h3>
          <Badge variant="outline" size="xs">
            {pool().length}
          </Badge>
        </div>
        <Show when={!canMutate()}>
          <Badge variant="secondary" size="xs">
            {t('state_missing_permissions')}
          </Badge>
        </Show>
      </Panel.Header>

      <Panel.Toolbar class="justify-between gap-2">
        <span class="truncate font-mono text-xs text-ink-muted">
          {directory.value()}
        </span>
        <div class="flex items-center gap-1.5">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            disabled={poolState.loading() || busy()}
            onClick={() => {
              void poolState.reload();
            }}
          >
            {t('action_refresh')}
          </Button>
          <Button
            type="button"
            variant="primary"
            size="sm"
            disabled={!canMutate() || busy()}
            onClick={() => {
              resetCreateForm();
              setCreateOpen(true);
            }}
          >
            {t('action_create_worktree')}
          </Button>
        </div>
      </Panel.Toolbar>

      <Panel.Body scroll class="p-3">
        <Show
          when={pool().length > 0}
          fallback={
            <EmptyStatePanel
              centered
              title={t('state_no_worktrees')}
              description={t('state_no_worktrees_description')}
              primaryAction={
                canMutate()
                  ? {
                      label: t('action_create_worktree'),
                      onClick: () => {
                        resetCreateForm();
                        setCreateOpen(true);
                      },
                    }
                  : undefined
              }
            />
          }
        >
          <div class="flex flex-col gap-2">
            <For each={pool()}>
              {(entry) => (
                <Card variant="outlined">
                  <Card.Header class="flex-row items-center justify-between gap-2">
                    <div class="flex min-w-0 items-center gap-2">
                      <Card.Title class="truncate font-mono text-xs">
                        {entry.name}
                      </Card.Title>
                      <Badge
                        variant={statusBadgeVariant(entry.status)}
                        size="xs"
                      >
                        {statusLabel(entry.status)}
                      </Badge>
                    </div>
                    <div class="flex shrink-0 items-center gap-1">
                      <Button
                        type="button"
                        variant="secondary"
                        size="xs"
                        disabled={
                          !canMutate() ||
                          busy() ||
                          entry.activeSessionId === currentSessionId()
                        }
                        onClick={() => {
                          void handleSwitch(entry);
                        }}
                      >
                        {t('action_switch_worktree')}
                      </Button>
                      <Button
                        type="button"
                        variant="danger-ghost"
                        size="xs"
                        disabled={!canMutate() || busy()}
                        onClick={() => {
                          if (entry.status === 'dirty') {
                            toast.failure(t('error_dirty_worktree'));
                            return;
                          }
                          setPendingPrune(entry);
                        }}
                      >
                        {t('action_prune_worktree')}
                      </Button>
                    </div>
                  </Card.Header>
                  <Card.Body class="pt-0">
                    <dl class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-xs">
                      <dt class="text-ink-muted">{t('label_path')}</dt>
                      <dd class="truncate font-mono text-ink">{entry.path}</dd>
                      <Show when={entry.branch}>
                        {(branch) => (
                          <>
                            <dt class="text-ink-muted">{t('label_branch')}</dt>
                            <dd class="truncate font-mono text-ink">
                              {branch()}
                            </dd>
                          </>
                        )}
                      </Show>
                      <dt class="text-ink-muted">{t('badge_head')}</dt>
                      <dd class="truncate font-mono text-ink-muted">
                        {entry.head.slice(0, 12)}
                      </dd>
                    </dl>
                  </Card.Body>
                </Card>
              )}
            </For>
          </div>
        </Show>
      </Panel.Body>

      <Dialog
        open={createOpen()}
        onOpenChange={(open: boolean) => {
          setCreateOpen(open);
          if (!open) resetCreateForm();
        }}
        aria-label={t('dialog_create_title')}
      >
        <Panel>
          <Panel.Header class="flex-col items-start gap-1 py-3">
            <Dialog.Title class="text-sm font-semibold text-ink">
              {t('dialog_create_title')}
            </Dialog.Title>
            <Dialog.Description class="text-xs text-ink-muted">
              {t('dialog_create_description')}
            </Dialog.Description>
          </Panel.Header>
          <Panel.Body class="flex flex-col gap-3 p-4">
            <label class="flex flex-col gap-1 text-xs text-ink-muted">
              <span>{t('label_worktree_name')}</span>
              <Input
                value={nameInput()}
                placeholder={t('placeholder_worktree_name')}
                aria-label={t('label_worktree_name')}
                onInput={(e: Event & { currentTarget: HTMLInputElement }) =>
                  setNameInput(e.currentTarget.value)
                }
              />
            </label>
            <label class="flex flex-col gap-1 text-xs text-ink-muted">
              <span>{t('label_base_ref')}</span>
              <Input
                value={baseRefInput()}
                placeholder={t('placeholder_base_ref')}
                aria-label={t('label_base_ref')}
                onInput={(e: Event & { currentTarget: HTMLInputElement }) =>
                  setBaseRefInput(e.currentTarget.value)
                }
              />
            </label>
            <Show when={createError()}>
              {(err) => <p class="text-xs text-failure">{err()}</p>}
            </Show>
          </Panel.Body>
          <Dialog.Footer class="justify-end gap-2">
            <Button
              type="button"
              variant="ghost"
              size="sm"
              disabled={busy()}
              onClick={() => {
                setCreateOpen(false);
                resetCreateForm();
              }}
            >
              {t('action_cancel')}
            </Button>
            <Button
              type="button"
              variant="primary"
              size="sm"
              loading={busy()}
              onClick={() => {
                void handleCreate();
              }}
            >
              {t('action_create_worktree')}
            </Button>
          </Dialog.Footer>
        </Panel>
      </Dialog>

      <ConfirmDialog
        open={pendingPrune() !== null}
        onOpenChange={(open: boolean) => {
          if (!open) setPendingPrune(null);
        }}
        title={t('dialog_prune_title')}
        body={t('dialog_prune_description', {
          name: pendingPrune()?.name ?? '',
        })}
        confirmLabel={t('action_confirm_prune')}
        cancelLabel={t('action_cancel')}
        tone="danger"
        pending={busy()}
        onConfirm={() => {
          void handleConfirmPrune();
        }}
      />
    </Panel>
  );
}

export function GitWorktreesSettingsPage(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const directory = useHostSetting<string>(
    props.host,
    'directory',
    '.agents/worktrees'
  );
  const namePrefix = useHostSetting<string>(props.host, 'name-prefix', 'rox-');
  const retainOnArchive = useHostSetting<boolean>(
    props.host,
    'retain-on-archive',
    true
  );

  const [dirDraft, setDirDraft] = createSignal(directory.value());
  const [prefixDraft, setPrefixDraft] = createSignal(namePrefix.value());
  const [saving, setSaving] = createSignal(false);

  const saveTextSettings = async () => {
    setSaving(true);
    try {
      await directory.set(dirDraft().trim() || '.agents/worktrees');
      await namePrefix.set(prefixDraft().trim() || 'rox-');
      toast.success(t('toast_settings_saved'));
    } catch {
      toast.failure(t('error_invalid_argument'));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Panel aria-label={t('panel_settings')}>
      <Panel.Header>
        <h3 class="text-sm font-medium text-ink">{t('panel_settings')}</h3>
      </Panel.Header>
      <Panel.Body scroll class="p-3">
        <Card variant="outlined">
          <Card.Header>
            <Card.Description>{t('help_overview')}</Card.Description>
          </Card.Header>
          <Card.Body class="flex flex-col gap-3">
            <label class="flex flex-col gap-1 text-xs text-ink-muted">
              <span>{t('setting_directory_label')}</span>
              <Input
                value={dirDraft()}
                aria-label={t('setting_directory_label')}
                onInput={(e: Event & { currentTarget: HTMLInputElement }) =>
                  setDirDraft(e.currentTarget.value)
                }
              />
            </label>
            <label class="flex flex-col gap-1 text-xs text-ink-muted">
              <span>{t('setting_name-prefix_label')}</span>
              <Input
                value={prefixDraft()}
                aria-label={t('setting_name-prefix_label')}
                onInput={(e: Event & { currentTarget: HTMLInputElement }) =>
                  setPrefixDraft(e.currentTarget.value)
                }
              />
            </label>
            <ToggleSwitch
              size="md"
              checked={retainOnArchive.value()}
              label={t('setting_retain-on-archive_label')}
              onChange={(checked: boolean) => {
                void retainOnArchive.set(checked);
              }}
            />
          </Card.Body>
          <Card.Footer class="justify-end">
            <Button
              type="button"
              variant="primary"
              size="sm"
              loading={saving()}
              onClick={() => {
                void saveTextSettings();
              }}
            >
              {t('action_save_settings')}
            </Button>
          </Card.Footer>
        </Card>
      </Panel.Body>
    </Panel>
  );
}
