import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  ConfirmDialog,
  CountBadge,
  EmptyStatePanel,
  Panel,
  toast,
  useHostSetting,
  useHostStorage,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import { createMemo, createSignal, For, Show } from 'solid-js';
import {
  createRedactedAudit,
  detectPeerConflicts,
  emptySharedWorktreeState,
  redactJoinCode,
  SHARED_WORKTREE_KEY,
  type SharedWorktreeState,
  type WorktreeCheckpoint,
} from './model';

export function SharedWorktreePanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const maxCheckpoints = useHostSetting<number>(
    props.host,
    'max-checkpoints',
    25
  );
  const stateStore = useHostStorage<SharedWorktreeState>(
    props.host,
    SHARED_WORKTREE_KEY,
    emptySharedWorktreeState()
  );
  const [pendingRewind, setPendingRewind] =
    createSignal<WorktreeCheckpoint | null>(null);
  const [busy, setBusy] = createSignal(false);

  const current = () => stateStore.value() ?? emptySharedWorktreeState();
  const conflicts = createMemo(() => detectPeerConflicts(current().changes));
  const conflictPaths = createMemo(
    () => new Set(conflicts().map((conflict) => conflict.path))
  );
  const canShare = () => props.host.permissions.has('sessions.share');
  const canWrite = () => props.host.permissions.has('files.write');

  const updateShare = async (action: 'enable' | 'rotate' | 'revoke') => {
    setBusy(true);
    try {
      const nextToken =
        action === 'revoke' ? undefined : `join-${Date.now()}-${Math.random()}`;
      const nextState: SharedWorktreeState = {
        ...current(),
        status: action === 'revoke' ? 'revoked' : 'active',
        joinFingerprint: nextToken
          ? redactJoinCode(nextToken)
          : current().joinFingerprint,
        audit: [
          createRedactedAudit(action, `share_${action}`, nextToken),
          ...current().audit,
        ].slice(0, 50),
      };
      await stateStore.set(nextState);
      toast.success(t('toast_share_updated'));
    } catch {
      toast.failure(t('error_action_failed'));
    } finally {
      setBusy(false);
    }
  };

  const handleSync = async () => {
    setBusy(true);
    try {
      const checkpoint: WorktreeCheckpoint = {
        id: `cp-${Date.now()}`,
        label: `sync-${current().checkpoints.length + 1}`,
        createdAt: new Date().toISOString(),
        fileCount: current().changes.length,
      };
      const nextState: SharedWorktreeState = {
        ...current(),
        checkpoints: [checkpoint, ...current().checkpoints].slice(
          0,
          Math.max(5, maxCheckpoints.value())
        ),
        audit: [
          createRedactedAudit('sync', `conflicts=${conflicts().length}`),
          ...current().audit,
        ].slice(0, 50),
      };
      await stateStore.set(nextState);
      toast.success(t('toast_synced', { conflicts: conflicts().length }));
    } catch {
      toast.failure(t('error_action_failed'));
    } finally {
      setBusy(false);
    }
  };

  const handleConfirmRewind = async () => {
    const checkpoint = pendingRewind();
    if (!checkpoint) return;
    setBusy(true);
    try {
      const nextState: SharedWorktreeState = {
        ...current(),
        audit: [
          createRedactedAudit('rewind', `checkpoint=${checkpoint.id}`),
          ...current().audit,
        ].slice(0, 50),
      };
      await stateStore.set(nextState);
      toast.success(t('toast_rewound', { label: checkpoint.label }));
    } catch {
      toast.failure(t('error_action_failed'));
    } finally {
      setBusy(false);
      setPendingRewind(null);
    }
  };

  return (
    <Panel
      data-testid="shared-worktree-panel"
      aria-label={t('panel_shared_worktree')}
    >
      <Panel.Header class="justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <h3 class="truncate text-sm font-medium text-ink">
            {t('panel_shared_worktree')}
          </h3>
          <Badge
            size="xs"
            variant={current().status === 'active' ? 'success' : 'outline'}
          >
            {current().status === 'active'
              ? t('label_share_active')
              : t('label_share_revoked')}
          </Badge>
        </div>
        <Button
          type="button"
          variant="secondary"
          size="xs"
          disabled={busy()}
          data-testid="shared-worktree-sync"
          onClick={() => {
            void handleSync();
          }}
        >
          {t('action_sync')}
        </Button>
      </Panel.Header>

      <Panel.Body scroll class="flex flex-col gap-3 p-3 text-xs">
        <Card variant="outlined" data-testid="shared-worktree-access">
          <Card.Header class="flex-row items-center justify-between gap-2">
            <Card.Title class="text-xs font-medium text-ink">
              {t('label_share_state')}
            </Card.Title>
            <span class="font-mono text-ink-muted">
              {t('label_fingerprint', {
                fingerprint: current().joinFingerprint,
              })}
            </span>
          </Card.Header>
          <Card.Body class="flex flex-wrap gap-1.5 pt-0">
            <Show
              when={current().status === 'active'}
              fallback={
                <Button
                  type="button"
                  variant="primary"
                  size="xs"
                  disabled={!canShare() || busy()}
                  onClick={() => {
                    void updateShare('enable');
                  }}
                >
                  {t('action_enable_share')}
                </Button>
              }
            >
              <Button
                type="button"
                variant="secondary"
                size="xs"
                disabled={!canShare() || busy()}
                onClick={() => {
                  void updateShare('rotate');
                }}
              >
                {t('action_rotate_code')}
              </Button>
              <Button
                type="button"
                variant="danger-ghost"
                size="xs"
                disabled={!canShare() || busy()}
                onClick={() => {
                  void updateShare('revoke');
                }}
              >
                {t('action_revoke_share')}
              </Button>
            </Show>
          </Card.Body>
        </Card>

        <Show when={conflicts().length > 0}>
          <Card
            variant="outlined"
            class="border-failure/40 bg-failure/10"
            data-testid="shared-worktree-conflicts"
          >
            <Card.Header class="flex-row items-center justify-between gap-2">
              <Card.Title class="text-xs font-medium text-failure-ink">
                {t('label_conflicts', { count: conflicts().length })}
              </Card.Title>
            </Card.Header>
            <Card.Body class="flex flex-col gap-1 pt-0">
              <For each={conflicts()}>
                {(conflict) => (
                  <div class="flex items-center justify-between gap-2">
                    <span class="truncate font-mono text-ink">
                      {conflict.path}
                    </span>
                    <span class="shrink-0 text-ink-muted">
                      {`${conflict.peers.join(' / ')} (${t('label_lines_range', { start: conflict.startLine, end: conflict.endLine })})`}
                    </span>
                  </div>
                )}
              </For>
            </Card.Body>
          </Card>
        </Show>

        <Card variant="outlined">
          <Card.Header class="flex-row items-center gap-2">
            <Card.Title class="text-xs font-medium text-ink">
              {t('label_changes')}
            </Card.Title>
            <CountBadge count={current().changes.length} variant="neutral" />
          </Card.Header>
          <Card.Body class="flex flex-col gap-1.5 pt-0">
            <Show
              when={current().changes.length > 0}
              fallback={
                <EmptyStatePanel
                  title={t('label_no_changes')}
                  description={t('label_empty_description')}
                />
              }
            >
              <For each={current().changes}>
                {(change) => (
                  <div class="flex items-center justify-between gap-2 rounded-md border border-edge-muted px-2 py-1.5">
                    <div class="min-w-0">
                      <div class="truncate font-mono text-ink">
                        {change.path}
                      </div>
                      <div class="text-ink-subtle">
                        {`${change.peerName} (${t('label_lines_range', { start: change.startLine, end: change.endLine })})`}
                      </div>
                    </div>
                    <Show when={conflictPaths().has(change.path)}>
                      <Badge size="xs" variant="accent">
                        {t('label_conflict_badge')}
                      </Badge>
                    </Show>
                  </div>
                )}
              </For>
            </Show>
          </Card.Body>
        </Card>

        <Card variant="outlined">
          <Card.Header class="flex-row items-center gap-2">
            <Card.Title class="text-xs font-medium text-ink">
              {t('label_checkpoints')}
            </Card.Title>
            <CountBadge
              count={current().checkpoints.length}
              variant="neutral"
            />
          </Card.Header>
          <Card.Body class="flex flex-col gap-1.5 pt-0">
            <Show
              when={current().checkpoints.length > 0}
              fallback={
                <p class="text-ink-muted">{t('label_no_checkpoints')}</p>
              }
            >
              <For each={current().checkpoints}>
                {(checkpoint) => (
                  <div
                    class="flex items-center justify-between gap-2 rounded-md border border-edge-muted px-2 py-1.5"
                    data-testid={`checkpoint-${checkpoint.id}`}
                  >
                    <div class="min-w-0">
                      <div class="truncate font-medium text-ink">
                        {checkpoint.label}
                      </div>
                      <div class="font-mono text-ink-subtle">
                        {checkpoint.id}
                      </div>
                    </div>
                    <Button
                      type="button"
                      variant="danger-ghost"
                      size="xs"
                      disabled={!canWrite() || busy()}
                      data-testid={`rewind-${checkpoint.id}`}
                      onClick={() => setPendingRewind(checkpoint)}
                    >
                      {t('action_rewind')}
                    </Button>
                  </div>
                )}
              </For>
            </Show>
          </Card.Body>
        </Card>
      </Panel.Body>

      <ConfirmDialog
        open={pendingRewind() !== null}
        onOpenChange={(open: boolean) => {
          if (!open) setPendingRewind(null);
        }}
        title={t('dialog_rewind_title')}
        body={t('dialog_rewind_description', {
          label: pendingRewind()?.label ?? '',
          id: pendingRewind()?.id ?? '',
        })}
        confirmLabel={t('action_confirm_rewind')}
        cancelLabel={t('action_cancel')}
        tone="danger"
        pending={busy()}
        onConfirm={() => {
          void handleConfirmRewind();
        }}
      />
    </Panel>
  );
}
