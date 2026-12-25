// SolidJS UI contributions for `rox.environment-modal-sandbox`.

import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  ConfirmDialog,
  EmptyStatePanel,
  Input,
  Panel,
  Tabs,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { createResource, createSignal, For, type JSX, Show } from 'solid-js';
import {
  clampIdleTimeout,
  deleteSandboxRecord,
  isValidOptionalModalSecretRef,
  loadSandboxes,
  type ModalSandboxRecord,
  queueSandboxAction,
  type SandboxStatus,
} from './model';

function statusBadgeClass(status: SandboxStatus): string | undefined {
  if (status === 'destroyed')
    return 'border-failure/40 bg-failure-bg text-failure-ink';
  if (status === 'detached' || status === 'stopped') {
    return 'border-warning/40 bg-warning-bg text-warning-ink';
  }
  return undefined;
}

export function ModalPanel(props: ComponentProps): JSX.Element {
  const [activeTab, setActiveTab] = createSignal<'sandboxes' | 'config'>(
    'sandboxes'
  );
  const [newLabel, setNewLabel] = createSignal('');
  const [secretRefDraft, setSecretRefDraft] = createSignal('');
  const [destroyTarget, setDestroyTarget] =
    createSignal<ModalSandboxRecord | null>(null);

  const secretRefSetting = useHostSetting<string>(
    props.host,
    'modal-secret-ref',
    ''
  );
  const imageSetting = useHostSetting<string>(
    props.host,
    'default-image',
    'debian-slim'
  );
  const idleSetting = useHostSetting<number>(
    props.host,
    'idle-timeout-secs',
    600
  );

  const [sandboxes, { refetch }] = createResource(() =>
    loadSandboxes(props.host)
  );

  const currentRefValid = () =>
    isValidOptionalModalSecretRef(secretRefSetting.value());
  const draftRefValid = () => isValidOptionalModalSecretRef(secretRefDraft());

  const handleSaveSecretRef = async () => {
    const trimmed = secretRefDraft().trim();
    if (!isValidOptionalModalSecretRef(trimmed)) {
      props.host.ui.toast('toast_raw_secret_rejected');
      return;
    }
    await secretRefSetting.set(trimmed);
    setSecretRefDraft('');
    props.host.ui.toast('toast_secret_ref_saved');
  };

  const handleCreate = async () => {
    const label = newLabel().trim();
    if (!label) return;
    if (
      !secretRefSetting.value().trim() ||
      !isValidOptionalModalSecretRef(secretRefSetting.value())
    ) {
      props.host.ui.toast('toast_secret_ref_required');
      return;
    }
    const sandboxId = `sb-${Date.now()}`;
    await queueSandboxAction(props.host, sandboxId, 'create', {
      label,
      image: imageSetting.value(),
    });
    setNewLabel('');
    props.host.ui.toast('toast_action_queued');
    await refetch();
  };

  const handleLifecycle = async (
    sandboxId: string,
    action: 'start' | 'stop' | 'snapshot' | 'restore',
    snapshotId?: string
  ) => {
    await queueSandboxAction(props.host, sandboxId, action, { snapshotId });
    props.host.ui.toast('toast_action_queued');
    await refetch();
  };

  const handleConfirmDestroy = async () => {
    const target = destroyTarget();
    setDestroyTarget(null);
    if (!target) return;
    await queueSandboxAction(props.host, target.sandboxId, 'destroy');
    await deleteSandboxRecord(props.host, target.sandboxId);
    props.host.ui.toast('toast_sandbox_destroyed');
    await refetch();
  };

  return (
    <Panel
      class="text-sm text-ink"
      data-testid="modal-sandbox-panel"
      aria-label={props.host.ui.t('aria_panel')}
    >
      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <Card variant="outlined">
          <Card.Header>
            <div class="flex flex-wrap items-center justify-between gap-2">
              <Card.Title>{props.host.ui.t('panel_modal_sandbox')}</Card.Title>
              <Badge
                variant={
                  secretRefSetting.value().trim() && currentRefValid()
                    ? 'success'
                    : 'outline'
                }
                size="xs"
                class={
                  !currentRefValid()
                    ? 'border-failure/40 bg-failure-bg text-failure-ink'
                    : undefined
                }
                data-testid="modal-auth-badge"
              >
                {!currentRefValid()
                  ? props.host.ui.t('status_ref_invalid')
                  : secretRefSetting.value().trim()
                    ? props.host.ui.t('status_ref_configured')
                    : props.host.ui.t('status_ref_missing')}
              </Badge>
            </div>
            <Card.Description>
              {props.host.ui.t('card_summary')}
            </Card.Description>
          </Card.Header>
          <Card.Body class="flex flex-col gap-2">
            <Show when={!currentRefValid()}>
              <p
                role="alert"
                class="text-xs text-failure-ink"
                data-testid="modal-ref-error"
              >
                {props.host.ui.t('diag_raw_secret_rejected')}
              </p>
            </Show>
            <div class="flex flex-wrap items-center gap-2">
              <Input
                value={newLabel()}
                placeholder={props.host.ui.t('placeholder_sandbox_label')}
                aria-label={props.host.ui.t('aria_sandbox_label')}
                data-testid="modal-new-label-input"
                onInput={(
                  e: InputEvent & { currentTarget: HTMLInputElement }
                ) => setNewLabel(e.currentTarget.value)}
              />
              <Button
                variant="primary"
                size="xs"
                disabled={newLabel().trim().length === 0}
                data-testid="modal-create-btn"
                onClick={() => void handleCreate()}
              >
                {props.host.ui.t('action_create')}
              </Button>
            </div>
          </Card.Body>
        </Card>

        <Tabs
          aria-label={props.host.ui.t('aria_tabs')}
          size="xs"
          value={activeTab()}
          onChange={(next: 'sandboxes' | 'config') => setActiveTab(next)}
          options={[
            {
              value: 'sandboxes',
              label: props.host.ui.t('tab_sandboxes'),
              count: (sandboxes() ?? []).length,
            },
            { value: 'config', label: props.host.ui.t('tab_config') },
          ]}
        />

        <Show
          when={activeTab() === 'sandboxes'}
          fallback={
            <Card variant="outlined" data-testid="modal-config-card">
              <Card.Body class="flex flex-col gap-3 p-3 text-xs">
                <div class="flex flex-col gap-1">
                  <span class="font-medium text-ink">
                    {props.host.ui.t('setting_secret_ref_label')}
                  </span>
                  <Input
                    value={secretRefDraft()}
                    placeholder={props.host.ui.t('placeholder_secret_ref')}
                    aria-label={props.host.ui.t('setting_secret_ref_label')}
                    data-testid="modal-secret-ref-input"
                    onInput={(
                      e: InputEvent & { currentTarget: HTMLInputElement }
                    ) => setSecretRefDraft(e.currentTarget.value)}
                  />
                  <Show when={!draftRefValid()}>
                    <p
                      role="alert"
                      class="text-failure-ink"
                      data-testid="modal-draft-ref-error"
                    >
                      {props.host.ui.t('diag_raw_secret_rejected')}
                    </p>
                  </Show>
                  <div class="flex items-center gap-2 pt-1">
                    <Button
                      variant="secondary"
                      size="xs"
                      disabled={!draftRefValid()}
                      data-testid="modal-save-ref-btn"
                      onClick={() => void handleSaveSecretRef()}
                    >
                      {props.host.ui.t('action_save_ref')}
                    </Button>
                    <span class="text-ink-muted">
                      {props.host.ui.t('value_idle_timeout', {
                        seconds: clampIdleTimeout(idleSetting.value()),
                      })}
                    </span>
                  </div>
                </div>

                <div class="flex flex-col gap-1">
                  <span class="font-medium text-ink">
                    {props.host.ui.t('setting_image_label')}
                  </span>
                  <Input
                    value={imageSetting.value()}
                    aria-label={props.host.ui.t('setting_image_label')}
                    data-testid="modal-image-input"
                    onInput={(
                      e: InputEvent & { currentTarget: HTMLInputElement }
                    ) => void imageSetting.set(e.currentTarget.value)}
                  />
                </div>
              </Card.Body>
            </Card>
          }
        >
          <Show
            when={(sandboxes() ?? []).length > 0}
            fallback={
              <EmptyStatePanel
                centered
                description={props.host.ui.t('empty_sandboxes')}
              />
            }
          >
            <div class="flex flex-col gap-2" data-testid="modal-sandbox-list">
              <For each={sandboxes() ?? []}>
                {(box) => (
                  <Card
                    variant="outlined"
                    data-testid={`modal-sandbox-${box.sandboxId}`}
                  >
                    <Card.Body class="flex flex-col gap-2 p-2.5 text-xs">
                      <div class="flex flex-wrap items-center justify-between gap-2">
                        <div class="flex flex-col">
                          <span class="font-medium text-ink">{box.label}</span>
                          <span class="font-mono text-ink-muted">
                            {box.sandboxId} / {box.image}
                          </span>
                        </div>
                        <Badge
                          variant={
                            box.status === 'running' ? 'success' : 'outline'
                          }
                          size="xs"
                          class={statusBadgeClass(box.status)}
                        >
                          {props.host.ui.t(`status_${box.status}`)}
                        </Badge>
                      </div>

                      <div class="flex flex-wrap items-center gap-1.5">
                        <Button
                          variant="outline"
                          size="xs"
                          data-testid={`modal-start-${box.sandboxId}`}
                          onClick={() =>
                            void handleLifecycle(box.sandboxId, 'start')
                          }
                        >
                          {props.host.ui.t('action_start')}
                        </Button>
                        <Button
                          variant="outline"
                          size="xs"
                          data-testid={`modal-stop-${box.sandboxId}`}
                          onClick={() =>
                            void handleLifecycle(box.sandboxId, 'stop')
                          }
                        >
                          {props.host.ui.t('action_stop')}
                        </Button>
                        <Button
                          variant="secondary"
                          size="xs"
                          data-testid={`modal-snapshot-${box.sandboxId}`}
                          onClick={() =>
                            void handleLifecycle(box.sandboxId, 'snapshot')
                          }
                        >
                          {props.host.ui.t('action_snapshot')}
                        </Button>
                        <Button
                          variant="danger-ghost"
                          size="xs"
                          data-testid={`modal-destroy-${box.sandboxId}`}
                          onClick={() => setDestroyTarget(box)}
                        >
                          {props.host.ui.t('action_destroy')}
                        </Button>
                      </div>

                      <Show when={box.snapshots.length > 0}>
                        <div class="flex flex-col gap-1 border-t border-edge-muted pt-2">
                          <span class="font-medium text-ink-muted">
                            {props.host.ui.t('label_snapshots')}
                          </span>
                          <For each={box.snapshots}>
                            {(snap) => (
                              <div class="flex items-center justify-between gap-2">
                                <span class="font-mono text-ink">
                                  {snap.label} ({snap.snapshotId})
                                </span>
                                <Button
                                  variant="outline"
                                  size="xs"
                                  data-testid={`modal-restore-${snap.snapshotId}`}
                                  onClick={() =>
                                    void handleLifecycle(
                                      box.sandboxId,
                                      'restore',
                                      snap.snapshotId
                                    )
                                  }
                                >
                                  {props.host.ui.t('action_restore')}
                                </Button>
                              </div>
                            )}
                          </For>
                        </div>
                      </Show>
                    </Card.Body>
                  </Card>
                )}
              </For>
            </div>
          </Show>
        </Show>

        <ConfirmDialog
          open={destroyTarget() !== null}
          onOpenChange={(open: boolean) => {
            if (!open) setDestroyTarget(null);
          }}
          tone="danger"
          title={props.host.ui.t('confirm_destroy_title', {
            label: destroyTarget()?.label ?? '',
          })}
          body={props.host.ui.t('confirm_destroy_body')}
          confirmLabel={props.host.ui.t('action_destroy')}
          cancelLabel={props.host.ui.t('action_cancel')}
          onConfirm={() => {
            void handleConfirmDestroy();
          }}
        />
      </Panel.Body>
    </Panel>
  );
}
