/** Settings page: interactive delegation preset editor persisted in host.storage. */
import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  ConfirmDialog,
  CountBadge,
  EmptyStatePanel,
  Panel,
  TextField,
  ToggleSwitch,
  toast,
  useHostSetting,
  useHostStorage,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import { createMemo, createSignal, For, type JSX, Show } from 'solid-js';
import {
  ADVANCE_KEY,
  type DelegationPreset,
  MAX_PRESET_INSTRUCTIONS_LENGTH,
  MAX_PRESET_NAME_LENGTH,
  MAX_PRESETS,
  normalizePresets,
  PRESETS_STORAGE_KEY,
  presetsOf,
  saveStoredPresets,
} from '../core/delegate';

export function PresetsPage(props: ComponentProps): JSX.Element {
  const t = useHostTranslate(props.host);
  const storedPresets = useHostStorage<DelegationPreset[]>(
    props.host,
    PRESETS_STORAGE_KEY
  );
  const advanceSetting = useHostSetting<boolean>(props.host, ADVANCE_KEY, true);

  const presets = createMemo<DelegationPreset[]>(() => {
    const fromStorage = storedPresets.value();
    if (fromStorage !== undefined) return normalizePresets(fromStorage);
    return presetsOf(props.host);
  });

  const [editingIndex, setEditingIndex] = createSignal<number | 'new' | null>(
    null
  );
  const [name, setName] = createSignal('');
  const [agentId, setAgentId] = createSignal('');
  const [instructions, setInstructions] = createSignal('');
  const [formError, setFormError] = createSignal<string | null>(null);
  const [deleteTarget, setDeleteTarget] = createSignal<number | null>(null);
  const [saving, setSaving] = createSignal(false);

  const openCreate = () => {
    if (presets().length >= MAX_PRESETS) {
      setFormError(t('error_preset_limit'));
      return;
    }
    setEditingIndex('new');
    setName('');
    setAgentId('');
    setInstructions('');
    setFormError(null);
  };

  const openEdit = (index: number) => {
    const preset = presets()[index];
    if (!preset) return;
    setEditingIndex(index);
    setName(preset.name);
    setAgentId(preset.agentId);
    setInstructions(preset.instructions ?? '');
    setFormError(null);
  };

  const closeEditor = () => {
    setEditingIndex(null);
    setFormError(null);
  };

  const commitPresets = async (next: DelegationPreset[]) => {
    setSaving(true);
    try {
      await saveStoredPresets(props.host, next);
      await storedPresets.reload();
    } catch (err) {
      const reason =
        err instanceof Error && err.message ? err.message : 'unknown';
      toast.failure(t('error_host_action_failed', { reason }));
      throw err;
    } finally {
      setSaving(false);
    }
  };

  const handleSave = async () => {
    const trimmedName = name().trim();
    const trimmedAgent = agentId().trim();
    const trimmedInstructions = instructions().trim();
    const target = editingIndex();
    if (
      target === null ||
      trimmedName.length === 0 ||
      trimmedName.length > MAX_PRESET_NAME_LENGTH ||
      trimmedAgent.length === 0
    ) {
      setFormError(t('error_preset_invalid'));
      return;
    }
    const list = presets();
    const duplicate = list.some(
      (item, idx) =>
        idx !== target && item.name.toLowerCase() === trimmedName.toLowerCase()
    );
    if (duplicate) {
      setFormError(t('error_preset_duplicate'));
      return;
    }
    if (target === 'new' && list.length >= MAX_PRESETS) {
      setFormError(t('error_preset_limit'));
      return;
    }

    const entry: DelegationPreset = {
      name: trimmedName,
      agentId: trimmedAgent,
      ...(trimmedInstructions.length > 0
        ? {
            instructions: trimmedInstructions.slice(
              0,
              MAX_PRESET_INSTRUCTIONS_LENGTH
            ),
          }
        : {}),
    };
    const next =
      target === 'new'
        ? [...list, entry]
        : list.map((item, idx) => (idx === target ? entry : item));

    try {
      await commitPresets(next);
      closeEditor();
      toast.success(t('toast_preset_saved'));
    } catch {
      // Error toast already reported.
    }
  };

  const handleMakeDefault = async (index: number) => {
    const list = presets();
    const chosen = list[index];
    if (!chosen || index === 0) return;
    const next = [chosen, ...list.filter((_, idx) => idx !== index)];
    try {
      await commitPresets(next);
      toast.success(t('toast_preset_saved'));
    } catch {
      // Error toast already reported.
    }
  };

  const handleConfirmDelete = async () => {
    const index = deleteTarget();
    if (index === null) return;
    const next = presets().filter((_, idx) => idx !== index);
    setDeleteTarget(null);
    try {
      await commitPresets(next);
      toast.success(t('toast_preset_deleted'));
    } catch {
      // Error toast already reported.
    }
  };

  return (
    <Panel class="size-full" aria-label={t('panel_presets')}>
      <Panel.Header class="justify-between gap-2">
        <div class="flex items-center gap-2">
          <h3 class="text-sm font-semibold text-ink">{t('panel_presets')}</h3>
          <CountBadge count={presets().length} variant="neutral" />
        </div>
        <Button
          size="xs"
          variant="primary"
          disabled={saving() || presets().length >= MAX_PRESETS}
          onClick={openCreate}
        >
          {t('action_add_preset')}
        </Button>
      </Panel.Header>

      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <p class="text-xs text-ink-muted">
          {t('setting_delegation_presets_help')}
        </p>

        <Card variant="outlined" class="p-3">
          <ToggleSwitch
            size="md"
            checked={advanceSetting.value()}
            label={t('setting_advance_status_label')}
            onChange={(checked: boolean) => {
              void advanceSetting.set(checked);
            }}
          />
        </Card>

        <Show when={editingIndex() !== null}>
          <Card
            variant="filled"
            class="flex flex-col gap-3 border-edge-muted bg-surface p-3"
            data-testid="preset-editor-card"
          >
            <TextField value={name()} onChange={setName}>
              <TextField.Label>{t('preset_name_label')}</TextField.Label>
              <TextField.Input
                placeholder={t('preset_name_placeholder')}
                maxLength={MAX_PRESET_NAME_LENGTH}
              />
            </TextField>

            <TextField value={agentId()} onChange={setAgentId}>
              <TextField.Label>{t('preset_agent_label')}</TextField.Label>
              <TextField.Input placeholder={t('preset_agent_placeholder')} />
            </TextField>

            <TextField value={instructions()} onChange={setInstructions}>
              <TextField.Label>
                {t('preset_instructions_label')}
              </TextField.Label>
              <TextField.TextArea
                placeholder={t('preset_instructions_placeholder')}
                maxLength={MAX_PRESET_INSTRUCTIONS_LENGTH}
              />
            </TextField>

            <Show when={formError()}>
              {(err) => (
                <p class="text-xs text-failure" role="alert">
                  {err()}
                </p>
              )}
            </Show>

            <div class="flex items-center justify-end gap-2">
              <Button size="xs" variant="ghost" onClick={closeEditor}>
                {t('action_cancel')}
              </Button>
              <Button
                size="xs"
                variant="primary"
                loading={saving()}
                onClick={() => {
                  void handleSave();
                }}
              >
                {t('action_save_preset')}
              </Button>
            </div>
          </Card>
        </Show>

        <Show
          when={presets().length > 0}
          fallback={
            <EmptyStatePanel centered title={t('presets_empty')}>
              <p class="text-sm text-ink-muted">{t('presets_empty')}</p>
            </EmptyStatePanel>
          }
        >
          <div class="flex flex-col gap-2" data-testid="presets-list">
            <For each={presets()}>
              {(preset, index) => (
                <Card
                  variant="outlined"
                  class="border-edge-muted p-3"
                  data-preset-name={preset.name}
                >
                  <Card.Header class="gap-1 p-0">
                    <div class="flex flex-wrap items-center gap-2">
                      <span class="text-sm font-medium text-ink">
                        {preset.name}
                      </span>
                      <Badge size="xs" variant="secondary">
                        {preset.agentId}
                      </Badge>
                      <Show when={index() === 0}>
                        <Badge size="xs" variant="accent">
                          {t('preset_default_badge')}
                        </Badge>
                      </Show>
                    </div>
                  </Card.Header>
                  <Show when={preset.instructions}>
                    {(text) => (
                      <Card.Body class="p-0 pt-1.5 text-xs text-ink-muted">
                        {text()}
                      </Card.Body>
                    )}
                  </Show>
                  <Card.Footer class="mt-2 flex items-center justify-end gap-1.5 border-t border-edge-divider p-0 pt-2">
                    <Show when={index() > 0}>
                      <Button
                        size="xs"
                        variant="ghost"
                        disabled={saving()}
                        onClick={() => {
                          void handleMakeDefault(index());
                        }}
                      >
                        {t('action_make_default')}
                      </Button>
                    </Show>
                    <Button
                      size="xs"
                      variant="outline"
                      disabled={saving()}
                      onClick={() => openEdit(index())}
                    >
                      {t('action_edit_preset')}
                    </Button>
                    <Button
                      size="xs"
                      variant="danger-ghost"
                      disabled={saving()}
                      onClick={() => setDeleteTarget(index())}
                    >
                      {t('action_delete_preset')}
                    </Button>
                  </Card.Footer>
                </Card>
              )}
            </For>
          </div>
        </Show>

        <ConfirmDialog
          open={deleteTarget() !== null}
          onOpenChange={(open: boolean) => {
            if (!open) setDeleteTarget(null);
          }}
          tone="danger"
          title={t('preset_confirm_delete_title', {
            preset:
              deleteTarget() !== null
                ? (presets()[deleteTarget() ?? 0]?.name ?? '')
                : '',
          })}
          body={t('preset_confirm_delete_body')}
          confirmLabel={t('action_delete_preset')}
          cancelLabel={t('action_cancel')}
          onConfirm={() => {
            void handleConfirmDelete();
          }}
        />
      </Panel.Body>
    </Panel>
  );
}
