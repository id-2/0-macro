// Clean-room SolidJS views for `rox.specialists` built on `@rox-one/extension-sdk/ui`.

import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  ConfirmDialog,
  CountBadge,
  Dialog,
  EmptyStatePanel,
  Input,
  Panel,
  Select,
  Tabs,
  TextField,
  ToggleSwitch,
  toast,
  useHostSetting,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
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
  bindSession,
  createSpecialist,
  deleteSpecialist,
  getActiveSpecialistForSession,
  linkProject,
  listSpecialistProjects,
  listSpecialistSessions,
  loadCatalog,
  MAX_INSTRUCTIONS_CHARS,
  MAX_MEMORY_CHARS,
  type ProjectLinkRole,
  type SpecialistError,
  type SpecialistRecord,
  subscribeSpecialistsRefresh,
  updateSpecialist,
} from './specialists';

type DetailTab = 'prompt' | 'memory' | 'settings' | 'links';

function errorMessageKey(err: unknown): string {
  const code = (err as Partial<SpecialistError>)?.code;
  switch (code) {
    case 'PROJECT_ALREADY_OWNED':
      return 'error_project_already_owned';
    case 'STATE_CONFLICT':
      return 'error_state_conflict';
    case 'MEMORY_FULL':
      return 'error_memory_full';
    case 'SETTINGS_INVALID_JSON':
      return 'error_settings_invalid_json';
    case 'SESSION_UNBOUND':
      return 'error_session_unbound';
    default:
      return 'error_invalid_input';
  }
}

function slugifyId(name: string): string {
  const base = name
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 32);
  const suffix = Math.random().toString(36).slice(2, 6);
  return base ? `${base}-${suffix}` : `specialist-${suffix}`;
}

export function SpecialistsRail(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const [catalog, { refetch }] = createResource(
    () => props.host.context.profileId,
    () => loadCatalog(props.host)
  );
  onCleanup(
    subscribeSpecialistsRefresh(() => {
      void refetch();
    })
  );

  const targetSessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : undefined;

  const [query, setQuery] = createSignal('');
  const [selectedId, setSelectedId] = createSignal<string | undefined>(
    undefined
  );
  const [activeTab, setActiveTab] = createSignal<DetailTab>('prompt');

  const [createOpen, setCreateOpen] = createSignal(false);
  const [newName, setNewName] = createSignal('');
  const [newRole, setNewRole] = createSignal('');
  const [newInstructions, setNewInstructions] = createSignal('');
  const [newError, setNewError] = createSignal<string | undefined>(undefined);

  const [nameDraft, setNameDraft] = createSignal('');
  const [roleDraft, setRoleDraft] = createSignal('');
  const [instructionsDraft, setInstructionsDraft] = createSignal('');
  const [memoryDraft, setMemoryDraft] = createSignal('');
  const [settingsDraft, setSettingsDraft] = createSignal('{}');
  const [linkProjectId, setLinkProjectId] = createSignal('');
  const [linkRole, setLinkRole] = createSignal<ProjectLinkRole>('member');
  const [saving, setSaving] = createSignal(false);

  const [deleteTarget, setDeleteTarget] = createSignal<
    SpecialistRecord | undefined
  >(undefined);

  const state = () =>
    catalog() ?? { specialists: [], projectLinks: [], sessionBindings: [] };

  const activeSessionSpecialist = createMemo(() => {
    const sid = targetSessionId();
    return sid ? getActiveSpecialistForSession(state(), sid) : undefined;
  });

  const filteredSpecialists = createMemo(() => {
    const term = query().trim().toLowerCase();
    if (!term) return state().specialists;
    return state().specialists.filter(
      (sp) =>
        sp.name.toLowerCase().includes(term) ||
        sp.role.toLowerCase().includes(term)
    );
  });

  const selectedSpecialist = createMemo(() => {
    const id = selectedId();
    if (!id) return undefined;
    return state().specialists.find((sp) => sp.id === id);
  });

  createEffect(() => {
    const current = selectedSpecialist();
    if (!current) return;
    setNameDraft(current.name);
    setRoleDraft(current.role);
    setInstructionsDraft(current.instructions);
    setMemoryDraft(current.memory);
    setSettingsDraft(current.settingsJson);
  });

  const handleCreate = async () => {
    setSaving(true);
    setNewError(undefined);
    try {
      const created = await createSpecialist(props.host, {
        id: slugifyId(newName()),
        name: newName(),
        role: newRole(),
        instructions: newInstructions(),
      });
      setNewName('');
      setNewRole('');
      setNewInstructions('');
      setCreateOpen(false);
      setSelectedId(created.id);
      toast.success(t('ui_toast_created'));
      await refetch();
    } catch (err) {
      const msg = t(errorMessageKey(err));
      setNewError(msg);
      toast.failure(msg);
    } finally {
      setSaving(false);
    }
  };

  const handleSaveSelected = async () => {
    const current = selectedSpecialist();
    if (!current) return;
    setSaving(true);
    try {
      await updateSpecialist(props.host, current.id, {
        name: nameDraft(),
        role: roleDraft(),
        instructions: instructionsDraft(),
        memory: memoryDraft(),
        settingsJson: settingsDraft(),
        expectedRevision: current.revision,
      });
      toast.success(t('ui_toast_updated'));
      await refetch();
    } catch (err) {
      toast.failure(t(errorMessageKey(err)));
      await refetch();
    } finally {
      setSaving(false);
    }
  };

  const handleAssignSession = async (specialistId: string) => {
    const sid = targetSessionId();
    if (!sid) return;
    try {
      await bindSession(props.host, specialistId, sid);
      toast.success(t('ui_toast_assigned'));
      await refetch();
    } catch (err) {
      toast.failure(t(errorMessageKey(err)));
    }
  };

  const handleLinkProject = async (specialistId: string) => {
    try {
      await linkProject(props.host, specialistId, linkProjectId(), linkRole());
      setLinkProjectId('');
      toast.success(t('ui_toast_linked'));
      await refetch();
    } catch (err) {
      toast.failure(t(errorMessageKey(err)));
    }
  };

  const handleConfirmDelete = async () => {
    const target = deleteTarget();
    if (!target) return;
    try {
      await deleteSpecialist(props.host, target.id);
      if (selectedId() === target.id) setSelectedId(undefined);
      setDeleteTarget(undefined);
      toast.success(t('ui_toast_deleted'));
      await refetch();
    } catch (err) {
      toast.failure(t(errorMessageKey(err)));
      setDeleteTarget(undefined);
    }
  };

  return (
    <Panel class="h-full" data-ext-panel="rox.specialists/specialists-rail">
      <Panel.Header class="justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <span class="truncate text-sm font-semibold text-ink">
            {t('panel_specialists')}
          </span>
          <CountBadge count={state().specialists.length} variant="neutral" />
        </div>
        <Button
          type="button"
          variant="primary"
          size="sm"
          data-testid="specialist-new-btn"
          onClick={() => {
            setNewError(undefined);
            setCreateOpen(true);
          }}
        >
          {t('ui_new_specialist')}
        </Button>
      </Panel.Header>

      <Panel.Toolbar>
        <Input
          type="search"
          size="sm"
          value={query()}
          aria-label={t('ui_search_placeholder')}
          placeholder={t('ui_search_placeholder')}
          data-testid="specialist-search"
          onInput={(event: InputEvent & { currentTarget: HTMLInputElement }) =>
            setQuery(event.currentTarget.value)
          }
        />
      </Panel.Toolbar>

      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <Show
          when={filteredSpecialists().length > 0}
          fallback={
            <EmptyStatePanel
              centered
              title={query().trim() ? t('ui_empty_filtered') : t('ui_empty')}
              description={t('help_overview')}
              primaryAction={
                query().trim()
                  ? undefined
                  : {
                      label: t('ui_new_specialist'),
                      onClick: () => setCreateOpen(true),
                    }
              }
            />
          }
        >
          <div class="flex flex-col gap-2" data-testid="specialists-list">
            <For each={filteredSpecialists()}>
              {(sp) => {
                const isActive = () => activeSessionSpecialist()?.id === sp.id;
                const isSelected = () => selectedId() === sp.id;
                return (
                  <Card
                    variant={isSelected() ? 'filled' : 'outlined'}
                    data-specialist-id={sp.id}
                    data-active={String(isActive())}
                    data-testid={`specialist-card-${sp.id}`}
                  >
                    <Card.Header class="gap-1 pb-2">
                      <div class="flex flex-wrap items-center justify-between gap-2">
                        <div class="flex min-w-0 items-center gap-1.5">
                          <span class="truncate text-sm font-semibold text-ink">
                            {sp.name}
                          </span>
                          <Badge variant="secondary" size="xs">
                            {sp.role}
                          </Badge>
                          <Show when={isActive()}>
                            <Badge variant="accent" size="xs">
                              {t('ui_active_badge')}
                            </Badge>
                          </Show>
                        </div>
                        <Badge variant="outline" size="xs">
                          {t('ui_revision_label', { revision: sp.revision })}
                        </Badge>
                      </div>
                    </Card.Header>
                    <Card.Body class="flex flex-wrap gap-2 pt-0 pb-2 text-xs text-ink-subtle">
                      <span data-projects-count>
                        {t('ui_projects')}:{' '}
                        {listSpecialistProjects(state(), sp.id).length}
                      </span>
                      <span data-sessions-count>
                        {t('ui_conversations')}:{' '}
                        {listSpecialistSessions(state(), sp.id).length}
                      </span>
                    </Card.Body>
                    <Card.Footer class="justify-end gap-1.5 py-2">
                      <Show when={targetSessionId() && !isActive()}>
                        <Button
                          type="button"
                          variant="ghost"
                          size="sm"
                          data-testid={`specialist-assign-${sp.id}`}
                          onClick={() => void handleAssignSession(sp.id)}
                        >
                          {t('ui_assign_here')}
                        </Button>
                      </Show>
                      <Button
                        type="button"
                        variant={isSelected() ? 'primary' : 'secondary'}
                        size="sm"
                        data-testid={`specialist-edit-${sp.id}`}
                        onClick={() =>
                          setSelectedId(isSelected() ? undefined : sp.id)
                        }
                      >
                        {t('ui_edit_title')}
                      </Button>
                      <Button
                        type="button"
                        variant="danger-ghost"
                        size="sm"
                        data-testid={`specialist-delete-${sp.id}`}
                        onClick={() => setDeleteTarget(sp)}
                      >
                        {t('ui_delete')}
                      </Button>
                    </Card.Footer>
                  </Card>
                );
              }}
            </For>
          </div>
        </Show>

        <Show when={selectedSpecialist()}>
          {(sp) => (
            <Card variant="filled" data-testid="specialist-editor">
              <Card.Header class="gap-2 pb-2">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <span class="text-sm font-semibold text-ink">
                    {sp().name}
                  </span>
                  <Badge variant="outline" size="xs">
                    {t('ui_hash_label', { hash: sp().memoryHash })}
                  </Badge>
                </div>
                <Tabs
                  aria-label={t('ui_edit_title')}
                  size="sm"
                  value={activeTab()}
                  options={[
                    { value: 'prompt', label: t('ui_tab_prompt') },
                    { value: 'memory', label: t('ui_tab_memory') },
                    { value: 'settings', label: t('ui_tab_settings') },
                    { value: 'links', label: t('ui_tab_links') },
                  ]}
                  onChange={(next: DetailTab) => setActiveTab(next)}
                />
              </Card.Header>
              <Card.Body class="flex flex-col gap-3 pt-0 pb-2">
                <Show when={activeTab() === 'prompt'}>
                  <TextField value={nameDraft()} onChange={setNameDraft}>
                    <TextField.Label>{t('ui_field_name')}</TextField.Label>
                    <TextField.Input data-testid="specialist-edit-name" />
                  </TextField>
                  <TextField value={roleDraft()} onChange={setRoleDraft}>
                    <TextField.Label>{t('ui_field_role')}</TextField.Label>
                    <TextField.Input data-testid="specialist-edit-role" />
                  </TextField>
                  <TextField
                    value={instructionsDraft()}
                    onChange={setInstructionsDraft}
                  >
                    <TextField.Label>
                      {t('ui_field_instructions')}
                    </TextField.Label>
                    <TextField.TextArea
                      rows={5}
                      data-testid="specialist-edit-instructions"
                    />
                    <TextField.Description>
                      {t('ui_chars_count', {
                        used: instructionsDraft().length,
                        max: MAX_INSTRUCTIONS_CHARS,
                      })}
                    </TextField.Description>
                  </TextField>
                </Show>

                <Show when={activeTab() === 'memory'}>
                  <TextField value={memoryDraft()} onChange={setMemoryDraft}>
                    <TextField.Label>{t('ui_field_memory')}</TextField.Label>
                    <TextField.TextArea
                      rows={6}
                      data-testid="specialist-edit-memory"
                    />
                    <TextField.Description>
                      {t('ui_chars_count', {
                        used: memoryDraft().length,
                        max: MAX_MEMORY_CHARS,
                      })}
                    </TextField.Description>
                  </TextField>
                </Show>

                <Show when={activeTab() === 'settings'}>
                  <TextField
                    value={settingsDraft()}
                    onChange={setSettingsDraft}
                  >
                    <TextField.Label>
                      {t('ui_field_settings_json')}
                    </TextField.Label>
                    <TextField.TextArea
                      rows={5}
                      data-testid="specialist-edit-settings"
                    />
                  </TextField>
                </Show>

                <Show when={activeTab() === 'links'}>
                  <div class="flex flex-col gap-2">
                    <For each={listSpecialistProjects(state(), sp().id)}>
                      {(link) => (
                        <div class="flex items-center justify-between gap-2 text-xs text-ink">
                          <span>{link.projectId}</span>
                          <Badge variant="secondary" size="xs">
                            {link.role === 'owner'
                              ? t('ui_role_owner')
                              : t('ui_role_member')}
                          </Badge>
                        </div>
                      )}
                    </For>
                    <div class="flex items-end gap-2">
                      <TextField
                        value={linkProjectId()}
                        onChange={setLinkProjectId}
                        class="flex-1"
                      >
                        <TextField.Label>
                          {t('ui_field_project_id')}
                        </TextField.Label>
                        <TextField.Input data-testid="specialist-link-project-input" />
                      </TextField>
                      <div class="w-28">
                        <Select
                          aria-label={t('ui_field_project_role')}
                          options={[
                            { value: 'member', label: t('ui_role_member') },
                            { value: 'owner', label: t('ui_role_owner') },
                          ]}
                          optionValue="value"
                          optionTextValue="label"
                          value={{
                            value: linkRole(),
                            label:
                              linkRole() === 'owner'
                                ? t('ui_role_owner')
                                : t('ui_role_member'),
                          }}
                          onChange={(opt: { value: string } | null) => {
                            if (opt) setLinkRole(opt.value as ProjectLinkRole);
                          }}
                        >
                          <Select.Trigger class="h-8 text-xs">
                            <Select.Value>
                              {(st: {
                                selectedOption: () =>
                                  | { label: string }
                                  | undefined;
                              }) =>
                                st.selectedOption()?.label ??
                                t('ui_role_member')
                              }
                            </Select.Value>
                            <Select.Icon />
                          </Select.Trigger>
                          <Select.Content portalScope="local">
                            <Select.Listbox />
                          </Select.Content>
                        </Select>
                      </div>
                      <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        data-testid="specialist-link-project-btn"
                        onClick={() => void handleLinkProject(sp().id)}
                      >
                        {t('ui_link_project')}
                      </Button>
                    </div>
                  </div>
                </Show>
              </Card.Body>
              <Show when={activeTab() !== 'links'}>
                <Card.Footer class="justify-end gap-1.5 py-2">
                  <Button
                    type="button"
                    variant="primary"
                    size="sm"
                    loading={saving()}
                    data-testid="specialist-save-btn"
                    onClick={() => void handleSaveSelected()}
                  >
                    {t('ui_save')}
                  </Button>
                </Card.Footer>
              </Show>
            </Card>
          )}
        </Show>
      </Panel.Body>

      <Dialog open={createOpen()} onOpenChange={setCreateOpen}>
        <Panel>
          <Panel.Header>
            <Dialog.Title class="text-sm font-semibold text-ink">
              {t('ui_create_title')}
            </Dialog.Title>
          </Panel.Header>
          <Panel.Body class="flex flex-col gap-3 p-4">
            <TextField value={newName()} onChange={setNewName}>
              <TextField.Label>{t('ui_field_name')}</TextField.Label>
              <TextField.Input data-testid="specialist-new-name" />
            </TextField>
            <TextField value={newRole()} onChange={setNewRole}>
              <TextField.Label>{t('ui_field_role')}</TextField.Label>
              <TextField.Input data-testid="specialist-new-role" />
            </TextField>
            <TextField value={newInstructions()} onChange={setNewInstructions}>
              <TextField.Label>{t('ui_field_instructions')}</TextField.Label>
              <TextField.TextArea
                rows={4}
                data-testid="specialist-new-instructions"
              />
            </TextField>
            <Show when={newError()}>
              {(msg) => (
                <p role="alert" class="text-xs text-failure">
                  {msg()}
                </p>
              )}
            </Show>
          </Panel.Body>
          <Dialog.Footer class="justify-end gap-2">
            <Button
              type="button"
              variant="ghost"
              disabled={saving()}
              onClick={() => setCreateOpen(false)}
            >
              {t('ui_cancel')}
            </Button>
            <Button
              type="button"
              variant="primary"
              loading={saving()}
              data-testid="specialist-create-submit"
              onClick={() => void handleCreate()}
            >
              {t('ui_save')}
            </Button>
          </Dialog.Footer>
        </Panel>
      </Dialog>

      <ConfirmDialog
        open={deleteTarget() !== undefined}
        onOpenChange={(open: boolean) => {
          if (!open) setDeleteTarget(undefined);
        }}
        tone="danger"
        title={t('ui_delete_confirm_title')}
        body={t('ui_delete_confirm_body', {
          name: deleteTarget()?.name ?? '',
        })}
        confirmLabel={t('ui_delete')}
        cancelLabel={t('ui_cancel')}
        onConfirm={() => void handleConfirmDelete()}
      />
    </Panel>
  );
}

export function SpecialistHeaderBadge(props: SlotProps<'thread-header-row'>) {
  const [catalog, { refetch }] = createResource(
    () =>
      props.props.conversation === 'agent'
        ? props.props.conversationId
        : undefined,
    () => loadCatalog(props.host)
  );
  onCleanup(
    subscribeSpecialistsRefresh((sessionId) => {
      if (!sessionId || sessionId === props.props.conversationId) {
        void refetch();
      }
    })
  );

  const specialist = createMemo(() => {
    if (props.props.conversation !== 'agent') return undefined;
    const loaded = catalog();
    if (!loaded) return undefined;
    return getActiveSpecialistForSession(loaded, props.props.conversationId);
  });

  return (
    <Show when={specialist()}>
      {(sp) => (
        <Button
          type="button"
          variant="ghost"
          size="xs"
          data-testid="specialist-header-badge"
          onClick={() => void props.host.ui.open('specialists-rail')}
        >
          <Badge variant="violet" size="xs">
            {sp().name}
          </Badge>
        </Button>
      )}
    </Show>
  );
}

export function SettingsPage(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const autoCompleteDays = useHostSetting<number>(
    props.host,
    'auto-complete-days',
    3
  );
  const autoArchiveEnabled = useHostSetting<boolean>(
    props.host,
    'auto-archive-enabled',
    false
  );
  const autoArchiveDays = useHostSetting<number>(
    props.host,
    'auto-archive-days',
    7
  );
  const [completeDraft, setCompleteDraft] = createSignal(
    String(autoCompleteDays.value())
  );
  const [archiveDraft, setArchiveDraft] = createSignal(
    String(autoArchiveDays.value())
  );

  const saveNumber = async (
    raw: string,
    min: number,
    max: number,
    setter: (value: number) => Promise<void>
  ) => {
    const parsed = Number.parseInt(raw, 10);
    if (Number.isNaN(parsed)) return;
    await setter(Math.max(min, Math.min(max, parsed)));
    toast.success(t('ui_toast_updated'));
  };

  return (
    <Panel data-ext-settings="rox.specialists">
      <Panel.Header>
        <span class="text-sm font-semibold text-ink">
          {t('panel_settings')}
        </span>
      </Panel.Header>
      <Panel.Body class="flex flex-col gap-3 p-4">
        <Card variant="filled">
          <Card.Body class="flex flex-col gap-3">
            <div class="flex items-end gap-2">
              <TextField
                value={completeDraft()}
                onChange={setCompleteDraft}
                class="flex-1"
              >
                <TextField.Label>
                  {t('setting_auto-complete-days_label')}
                </TextField.Label>
                <TextField.Input type="number" min={0} max={365} />
              </TextField>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={() =>
                  void saveNumber(completeDraft(), 0, 365, autoCompleteDays.set)
                }
              >
                {t('ui_save')}
              </Button>
            </div>
            <ToggleSwitch
              size="md"
              label={t('setting_auto-archive-enabled_label')}
              checked={autoArchiveEnabled.value()}
              onChange={(checked: boolean) => {
                void autoArchiveEnabled.set(checked);
              }}
            />
            <div class="flex items-end gap-2">
              <TextField
                value={archiveDraft()}
                onChange={setArchiveDraft}
                class="flex-1"
              >
                <TextField.Label>
                  {t('setting_auto-archive-days_label')}
                </TextField.Label>
                <TextField.Input type="number" min={1} max={365} />
              </TextField>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={() =>
                  void saveNumber(archiveDraft(), 1, 365, autoArchiveDays.set)
                }
              >
                {t('ui_save')}
              </Button>
            </div>
          </Card.Body>
        </Card>
      </Panel.Body>
    </Panel>
  );
}
