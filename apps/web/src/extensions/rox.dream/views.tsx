// SolidJS views for `rox.dream`.

import type { ComponentProps } from '@rox-one/extension-sdk';
import { getExtensionUiKit, useHostTranslate } from '@rox-one/extension-sdk/ui';
import { createResource, createSignal, For, type JSX, Show } from 'solid-js';
import {
  DEFAULT_DREAM_STATE,
  type DreamBackup,
  type DreamState,
  loadDreamState,
  saveDreamState,
} from './model';

export function DreamPanel(props: ComponentProps): JSX.Element {
  const {
    Badge,
    Button,
    Card,
    ConfirmDialog,
    DiffView,
    EmptyStatePanel,
    Panel,
    toast,
  } = getExtensionUiKit();
  const t = useHostTranslate(props.host);

  const [state, setState] = createSignal<DreamState>(DEFAULT_DREAM_STATE);
  const [diffStyle, setDiffStyle] = createSignal<'split' | 'unified'>(
    'unified'
  );
  const [pendingRestore, setPendingRestore] = createSignal<DreamBackup | null>(
    null
  );

  let mutated = false;
  createResource(async () => {
    const loaded = await loadDreamState(props.host);
    if (!mutated) setState(loaded);
    return loaded;
  });

  const applyMerge = async () => {
    mutated = true;
    const backup: DreamBackup = {
      id: `bkp-${Date.now()}`,
      createdAt: new Date().toISOString(),
      entryCount: state().backups[0]?.entryCount ?? 0,
      note: 'Created before apply',
    };
    const next: DreamState = {
      ...state(),
      status: 'applied',
      backups: [backup, ...state().backups],
    };
    setState(next);
    await saveDreamState(props.host, next);
    toast.success(t('toast_applied'));
  };

  const discardDryRun = async () => {
    mutated = true;
    const next: DreamState = {
      ...state(),
      status: 'discarded',
    };
    setState(next);
    await saveDreamState(props.host, next);
    toast.alert(t('toast_discarded'));
  };

  const confirmRestore = async () => {
    if (!pendingRestore()) return;
    mutated = true;
    const next: DreamState = {
      ...state(),
      status: 'restored',
    };
    setState(next);
    await saveDreamState(props.host, next);
    setPendingRestore(null);
    toast.success(t('toast_restored'));
  };

  return (
    <Panel
      class="h-full min-h-0 text-sm text-ink"
      data-testid="dream-panel"
      aria-label={t('aria_dream_panel')}
    >
      <Panel.Header class="flex flex-wrap items-center justify-between gap-2">
        <span class="font-semibold text-ink">{t('panel_dream')}</span>
        <Badge
          size="xs"
          variant={
            state().status === 'applied' || state().status === 'restored'
              ? 'success'
              : 'outline'
          }
          class={
            state().status === 'pending_review'
              ? 'border-warning/35 bg-warning-bg text-warning-ink'
              : undefined
          }
          data-testid="dream-status-badge"
        >
          {t(`status_${state().status}`)}
        </Badge>
      </Panel.Header>

      <Panel.Toolbar class="flex flex-wrap items-center gap-2">
        <Button
          size="xs"
          variant="primary"
          disabled={state().status !== 'pending_review'}
          data-testid="dream-apply-button"
          onClick={() => {
            void applyMerge();
          }}
        >
          {t('action_apply')}
        </Button>
        <Button
          size="xs"
          variant="secondary"
          disabled={state().status !== 'pending_review'}
          data-testid="dream-discard-button"
          onClick={() => {
            void discardDryRun();
          }}
        >
          {t('action_discard')}
        </Button>
      </Panel.Toolbar>

      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <Card variant="outlined" data-testid="dream-dry-run-card">
          <Card.Header class="pb-1">
            <Card.Title class="text-xs font-semibold text-ink">
              {t('label_dry_run_diff')}
            </Card.Title>
          </Card.Header>
          <Card.Body class="p-2">
            <DiffView.Root
              patch={state().patch}
              diffStyle={diffStyle()}
              files={[
                {
                  path: 'memory/index.md',
                  kind: 'modified',
                  additions: state().additions,
                  deletions: state().deletions,
                  binary: false,
                  patchOmitted: false,
                },
              ]}
            >
              <div class="mb-2 flex justify-end">
                <DiffView.StyleToggle
                  value={diffStyle()}
                  onChange={setDiffStyle}
                />
              </div>
              <DiffView.Stack />
            </DiffView.Root>
          </Card.Body>
        </Card>

        <Card variant="outlined">
          <Card.Header class="pb-1">
            <Card.Title class="text-xs font-semibold text-ink">
              {t('label_backups')}
            </Card.Title>
          </Card.Header>
          <Card.Body class="flex flex-col gap-2 p-2.5 text-xs">
            <Show
              when={state().backups.length > 0}
              fallback={
                <EmptyStatePanel centered description={t('empty_backups')} />
              }
            >
              <For each={state().backups}>
                {(backup) => (
                  <div class="flex flex-wrap items-center justify-between gap-2 rounded border border-edge-muted bg-control px-2.5 py-2">
                    <div class="flex flex-col gap-0.5">
                      <span class="font-mono font-medium text-ink">
                        {backup.id}
                      </span>
                      <span class="text-ink-muted">
                        {backup.note} ({backup.entryCount})
                      </span>
                    </div>
                    <Button
                      size="xs"
                      variant="outline"
                      data-testid={`dream-restore-${backup.id}`}
                      onClick={() => setPendingRestore(backup)}
                    >
                      {t('action_restore')}
                    </Button>
                  </div>
                )}
              </For>
            </Show>
          </Card.Body>
        </Card>
      </Panel.Body>

      <ConfirmDialog
        open={pendingRestore() !== null}
        onOpenChange={(open: boolean) => {
          if (!open) setPendingRestore(null);
        }}
        title={t('dialog_restore_title')}
        body={t('dialog_restore_body', {
          backupId: pendingRestore()?.id ?? '',
        })}
        confirmLabel={t('action_confirm_restore')}
        cancelLabel={t('action_cancel')}
        tone="danger"
        onConfirm={() => {
          void confirmRestore();
        }}
      />
    </Panel>
  );
}
