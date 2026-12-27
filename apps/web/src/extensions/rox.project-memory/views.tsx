// SolidJS views for `rox.project-memory` (B05) built on `@rox-one/extension-sdk/ui`.

import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  Checkbox,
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
  createMemo,
  createResource,
  createSignal,
  For,
  type JSX,
  Show,
} from 'solid-js';
import {
  AGENT_INSTRUCTIONS_CATALOG_TEXT,
  collectMemoryTags,
  createProjectMemory,
  filterAndRankMemories,
  forgetProjectMemory,
  loadProjectMemories,
  MEMORY_KINDS,
  type MemoryKind,
  type MemoryScope,
  type ProjectMemoryError,
  type ProjectMemoryRecord,
  parseTagsInput,
  updateProjectMemory,
} from './model';

interface EditorDraft {
  readonly id?: string;
  readonly expectedVersion?: number;
  readonly name: string;
  readonly summary: string;
  readonly details: string;
  readonly kind: MemoryKind;
  readonly tagsText: string;
  readonly importanceText: string;
  readonly pinned: boolean;
  readonly sourceRef: string;
  readonly sourceKind: string;
  readonly authorAgent: string;
  readonly provider: string;
}

function emptyDraft(): EditorDraft {
  return {
    name: '',
    summary: '',
    details: '',
    kind: 'fact',
    tagsText: '',
    importanceText: '50',
    pinned: false,
    sourceRef: '',
    sourceKind: 'manual',
    authorAgent: 'user',
    provider: 'rox',
  };
}

function draftFromRecord(rec: ProjectMemoryRecord): EditorDraft {
  return {
    id: rec.id,
    expectedVersion: rec.version,
    name: rec.name,
    summary: rec.summary,
    details: rec.details ?? '',
    kind: rec.kind,
    tagsText: (rec.tags ?? []).join(', '),
    importanceText: String(rec.importance),
    pinned: rec.pinned,
    sourceRef: rec.source.reference,
    sourceKind: rec.source.kind,
    authorAgent: rec.source.authorAgent,
    provider: rec.source.provider,
  };
}

function mapErrorKey(err: unknown): string {
  const code = (err as Partial<ProjectMemoryError>)?.code;
  switch (code) {
    case 'name_exists':
      return 'error_name_exists';
    case 'version_conflict':
      return 'error_version_conflict';
    case 'not_found':
      return 'error_not_found_in_scope';
    default:
      return 'error_invalid_input';
  }
}

export function MemoryPanel(props: ComponentProps): JSX.Element {
  const t = useHostTranslate(props.host);
  const projectId = () =>
    props.target?.type === 'project' ? props.target.id : undefined;
  const [records, { refetch }] = createResource(projectId, (pid) =>
    loadProjectMemories(props.host, pid)
  );

  const [query, setQuery] = createSignal('');
  const [scope, setScope] = createSignal<MemoryScope>('all');
  const [kindFilter, setKindFilter] = createSignal<MemoryKind | 'all'>('all');
  const [tagFilter, setTagFilter] = createSignal<string>('all');

  const [editorOpen, setEditorOpen] = createSignal(false);
  const [draft, setDraft] = createSignal<EditorDraft>(emptyDraft());
  const [formError, setFormError] = createSignal<string | undefined>(undefined);
  const [saving, setSaving] = createSignal(false);

  const [deleteTarget, setDeleteTarget] = createSignal<
    ProjectMemoryRecord | undefined
  >(undefined);
  const [deleting, setDeleting] = createSignal(false);

  const availableTags = createMemo(() => collectMemoryTags(records() ?? []));
  const kindOptions = createMemo(() => [
    { value: 'all', label: t('ui_filter_kind_all') },
    ...MEMORY_KINDS.map((kind) => ({ value: kind, label: t(`kind_${kind}`) })),
  ]);
  const tagOptions = createMemo(() => [
    { value: 'all', label: t('ui_filter_tag_all') },
    ...availableTags().map((tag) => ({ value: tag, label: tag })),
  ]);
  const rankedHits = createMemo(() =>
    filterAndRankMemories(records() ?? [], {
      query: query(),
      kind: kindFilter(),
      tag: tagFilter(),
      scope: scope(),
    })
  );
  const hasFilters = () =>
    query().trim().length > 0 ||
    kindFilter() !== 'all' ||
    tagFilter() !== 'all' ||
    scope() !== 'all';

  const clearFilters = () => {
    setQuery('');
    setKindFilter('all');
    setTagFilter('all');
    setScope('all');
  };

  const openCreate = () => {
    setFormError(undefined);
    setDraft(emptyDraft());
    setEditorOpen(true);
  };

  const openEdit = (rec: ProjectMemoryRecord) => {
    setFormError(undefined);
    setDraft(draftFromRecord(rec));
    setEditorOpen(true);
  };

  const updateDraft = <K extends keyof EditorDraft>(
    key: K,
    value: EditorDraft[K]
  ) => {
    setDraft((current) => ({ ...current, [key]: value }));
  };

  const handleSave = async (pid: string) => {
    const current = draft();
    const importance = Number.parseInt(current.importanceText, 10);
    setSaving(true);
    setFormError(undefined);
    try {
      const payload = {
        name: current.name,
        summary: current.summary,
        details: current.details,
        kind: current.kind,
        tags: parseTagsInput(current.tagsText),
        importance: Number.isNaN(importance) ? 50 : importance,
        pinned: current.pinned,
        sourceRef: current.sourceRef,
        sourceKind: current.sourceKind,
        authorAgent: current.authorAgent,
        provider: current.provider,
      };
      if (current.id && current.expectedVersion !== undefined) {
        await updateProjectMemory(
          props.host,
          pid,
          current.id,
          current.expectedVersion,
          payload
        );
        toast.success(t('ui_toast_updated'));
      } else {
        await createProjectMemory(props.host, pid, payload);
        toast.success(t('ui_toast_created'));
      }
      setEditorOpen(false);
      await refetch();
    } catch (err) {
      const msg = t(mapErrorKey(err));
      setFormError(msg);
      toast.failure(msg);
    } finally {
      setSaving(false);
    }
  };

  const handleTogglePin = async (pid: string, rec: ProjectMemoryRecord) => {
    try {
      await updateProjectMemory(props.host, pid, rec.id, rec.version, {
        name: rec.name,
        summary: rec.summary,
        details: rec.details,
        kind: rec.kind,
        tags: rec.tags,
        importance: rec.importance,
        pinned: !rec.pinned,
        sourceRef: rec.source.reference,
        sourceKind: rec.source.kind,
        authorAgent: rec.source.authorAgent,
        provider: rec.source.provider,
      });
      await refetch();
    } catch (err) {
      toast.failure(t(mapErrorKey(err)));
      await refetch();
    }
  };

  const handleConfirmDelete = async (pid: string) => {
    const rec = deleteTarget();
    if (!rec) return;
    setDeleting(true);
    try {
      await forgetProjectMemory(props.host, pid, rec.id, rec.version);
      setDeleteTarget(undefined);
      toast.success(t('ui_toast_deleted'));
      await refetch();
    } catch (err) {
      toast.failure(t(mapErrorKey(err)));
      setDeleteTarget(undefined);
      await refetch();
    } finally {
      setDeleting(false);
    }
  };

  return (
    <Show
      when={projectId()}
      fallback={
        <EmptyStatePanel
          centered
          title={t('panel_memory')}
          description={t('ui_open_project_first')}
        />
      }
    >
      {(pid) => (
        <Panel class="h-full" data-testid="project-memory-panel">
          <Panel.Header class="justify-between gap-2">
            <div class="flex min-w-0 items-center gap-2">
              <span class="truncate text-sm font-semibold text-ink">
                {t('panel_memory')}
              </span>
              <CountBadge count={records()?.length ?? 0} variant="neutral" />
            </div>
            <Button
              type="button"
              variant="primary"
              size="sm"
              data-testid="project-memory-add-btn"
              onClick={openCreate}
            >
              {t('ui_add_record')}
            </Button>
          </Panel.Header>

          <Panel.Toolbar class="flex-col items-stretch gap-2">
            <Input
              type="search"
              size="sm"
              value={query()}
              aria-label={t('ui_search_placeholder')}
              placeholder={t('ui_search_placeholder')}
              data-testid="project-memory-search"
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setQuery(event.currentTarget.value)}
            />
            <div class="flex flex-wrap items-center gap-2">
              <Tabs
                aria-label={t('panel_memory')}
                size="sm"
                value={scope()}
                options={[
                  { value: 'all', label: t('ui_scope_all') },
                  { value: 'pinned', label: t('ui_scope_pinned') },
                  { value: 'recent', label: t('ui_scope_recent') },
                ]}
                onChange={(next: MemoryScope) => setScope(next)}
              />
              <div class="min-w-32 flex-1">
                <Select
                  aria-label={t('ui_filter_kind_label')}
                  options={kindOptions()}
                  optionValue="value"
                  optionTextValue="label"
                  value={kindOptions().find(
                    (opt) => opt.value === kindFilter()
                  )}
                  onChange={(opt: { value: string } | null) =>
                    setKindFilter((opt?.value as MemoryKind | 'all') ?? 'all')
                  }
                >
                  <Select.Trigger class="h-7 text-xs">
                    <Select.Value>
                      {(state: {
                        selectedOption: () => { label: string } | undefined;
                      }) =>
                        state.selectedOption()?.label ?? t('ui_filter_kind_all')
                      }
                    </Select.Value>
                    <Select.Icon />
                  </Select.Trigger>
                  <Select.Content portalScope="local">
                    <Select.Listbox />
                  </Select.Content>
                </Select>
              </div>
              <Show when={availableTags().length > 0}>
                <div class="min-w-32 flex-1">
                  <Select
                    aria-label={t('ui_filter_tag_label')}
                    options={tagOptions()}
                    optionValue="value"
                    optionTextValue="label"
                    value={tagOptions().find(
                      (opt) => opt.value === tagFilter()
                    )}
                    onChange={(opt: { value: string } | null) =>
                      setTagFilter(opt?.value ?? 'all')
                    }
                  >
                    <Select.Trigger class="h-7 text-xs">
                      <Select.Value>
                        {(state: {
                          selectedOption: () => { label: string } | undefined;
                        }) =>
                          state.selectedOption()?.label ??
                          t('ui_filter_tag_all')
                        }
                      </Select.Value>
                      <Select.Icon />
                    </Select.Trigger>
                    <Select.Content portalScope="local">
                      <Select.Listbox />
                    </Select.Content>
                  </Select>
                </div>
              </Show>
            </div>
          </Panel.Toolbar>

          <Panel.Body scroll class="p-3">
            <Show
              when={rankedHits().length > 0}
              fallback={
                <EmptyStatePanel
                  centered
                  title={hasFilters() ? t('ui_empty_filtered') : t('ui_empty')}
                  description={t('help_overview')}
                  primaryAction={
                    hasFilters()
                      ? { label: t('ui_clear_filters'), onClick: clearFilters }
                      : { label: t('ui_add_record'), onClick: openCreate }
                  }
                />
              }
            >
              <div
                class="flex flex-col gap-2"
                data-testid="project-memory-list"
              >
                <For each={rankedHits()}>
                  {(hit) => {
                    const rec = () => hit.record;
                    return (
                      <Card
                        variant="filled"
                        data-testid={`project-memory-card-${rec().id}`}
                        data-memory-id={rec().id}
                      >
                        <Card.Header class="gap-1.5 pb-2">
                          <div class="flex flex-wrap items-center justify-between gap-2">
                            <div class="flex min-w-0 flex-wrap items-center gap-1.5">
                              <span class="truncate text-sm font-semibold text-ink">
                                {rec().name}
                              </span>
                              <Badge variant="secondary" size="xs">
                                {t(`kind_${rec().kind}`)}
                              </Badge>
                              <Show when={rec().pinned}>
                                <Badge variant="accent" size="xs">
                                  {t('ui_pinned_badge')}
                                </Badge>
                              </Show>
                              <Badge variant="outline" size="xs">
                                {t('ui_version_badge', {
                                  version: rec().version,
                                })}
                              </Badge>
                              <Badge variant="ghost" size="xs">
                                {t('ui_importance_badge', {
                                  importance: rec().importance,
                                })}
                              </Badge>
                            </div>
                          </div>
                        </Card.Header>
                        <Card.Body class="flex flex-col gap-2 pt-0 pb-2">
                          <p class="text-sm text-ink">{rec().summary}</p>
                          <Show when={rec().details}>
                            {(details) => (
                              <p class="whitespace-pre-wrap text-xs text-ink-muted">
                                {details()}
                              </p>
                            )}
                          </Show>
                          <Show when={(rec().tags?.length ?? 0) > 0}>
                            <div class="flex flex-wrap gap-1">
                              <For each={rec().tags ?? []}>
                                {(tag) => (
                                  <Badge variant="outline" size="xs">
                                    {tag}
                                  </Badge>
                                )}
                              </For>
                            </div>
                          </Show>
                          <div class="flex flex-wrap items-center gap-2 text-xs text-ink-subtle">
                            <span>
                              {t('ui_source_label', {
                                source: rec().source.reference,
                              })}
                            </span>
                            <span>
                              {t('ui_provenance_meta', {
                                kind: rec().source.kind,
                                agent: rec().source.authorAgent,
                                provider: rec().source.provider,
                              })}
                            </span>
                          </div>
                        </Card.Body>
                        <Card.Footer class="justify-end gap-1.5 py-2">
                          <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            data-action="pin"
                            onClick={() => handleTogglePin(pid(), rec())}
                          >
                            {rec().pinned
                              ? t('ui_unpin_record')
                              : t('ui_pin_record')}
                          </Button>
                          <Button
                            type="button"
                            variant="secondary"
                            size="sm"
                            data-action="edit"
                            onClick={() => openEdit(rec())}
                          >
                            {t('ui_edit_record')}
                          </Button>
                          <Button
                            type="button"
                            variant="danger-ghost"
                            size="sm"
                            data-action="delete"
                            onClick={() => setDeleteTarget(rec())}
                          >
                            {t('ui_delete_record')}
                          </Button>
                        </Card.Footer>
                      </Card>
                    );
                  }}
                </For>
              </div>
            </Show>
          </Panel.Body>

          <Dialog open={editorOpen()} onOpenChange={setEditorOpen}>
            <Panel class="max-h-[85vh]">
              <Panel.Header>
                <Dialog.Title class="text-sm font-semibold text-ink">
                  {draft().id
                    ? t('ui_dialog_edit_title')
                    : t('ui_dialog_create_title')}
                </Dialog.Title>
              </Panel.Header>
              <Panel.Body scroll class="flex flex-col gap-3 p-4">
                <TextField
                  value={draft().name}
                  onChange={(value: string) => updateDraft('name', value)}
                >
                  <TextField.Label>{t('ui_field_name')}</TextField.Label>
                  <TextField.Input data-testid="memory-field-name" />
                </TextField>

                <TextField
                  value={draft().summary}
                  onChange={(value: string) => updateDraft('summary', value)}
                >
                  <TextField.Label>{t('ui_field_summary')}</TextField.Label>
                  <TextField.Input data-testid="memory-field-summary" />
                </TextField>

                <TextField
                  value={draft().details}
                  onChange={(value: string) => updateDraft('details', value)}
                >
                  <TextField.Label>{t('ui_field_details')}</TextField.Label>
                  <TextField.TextArea
                    rows={3}
                    data-testid="memory-field-details"
                  />
                </TextField>

                <div class="grid grid-cols-2 gap-3">
                  <div class="flex flex-col gap-1.5">
                    <span class="text-sm font-medium text-ink">
                      {t('ui_field_kind')}
                    </span>
                    <Select
                      aria-label={t('ui_field_kind')}
                      options={MEMORY_KINDS.map((kind) => ({
                        value: kind,
                        label: t(`kind_${kind}`),
                      }))}
                      optionValue="value"
                      optionTextValue="label"
                      value={{
                        value: draft().kind,
                        label: t(`kind_${draft().kind}`),
                      }}
                      onChange={(opt: { value: string } | null) => {
                        if (opt) updateDraft('kind', opt.value as MemoryKind);
                      }}
                    >
                      <Select.Trigger>
                        <Select.Value>
                          {(state: {
                            selectedOption: () => { label: string } | undefined;
                          }) =>
                            state.selectedOption()?.label ??
                            t(`kind_${draft().kind}`)
                          }
                        </Select.Value>
                        <Select.Icon />
                      </Select.Trigger>
                      <Select.Content portalScope="local">
                        <Select.Listbox />
                      </Select.Content>
                    </Select>
                  </div>

                  <TextField
                    value={draft().importanceText}
                    onChange={(value: string) =>
                      updateDraft('importanceText', value)
                    }
                  >
                    <TextField.Label>
                      {t('ui_field_importance')}
                    </TextField.Label>
                    <TextField.Input
                      type="number"
                      min={0}
                      max={100}
                      data-testid="memory-field-importance"
                    />
                  </TextField>
                </div>

                <TextField
                  value={draft().tagsText}
                  onChange={(value: string) => updateDraft('tagsText', value)}
                >
                  <TextField.Label>{t('ui_field_tags')}</TextField.Label>
                  <TextField.Input data-testid="memory-field-tags" />
                </TextField>

                <div class="grid grid-cols-2 gap-3">
                  <TextField
                    value={draft().sourceRef}
                    onChange={(value: string) =>
                      updateDraft('sourceRef', value)
                    }
                  >
                    <TextField.Label>
                      {t('ui_field_source_ref')}
                    </TextField.Label>
                    <TextField.Input data-testid="memory-field-source-ref" />
                  </TextField>

                  <TextField
                    value={draft().sourceKind}
                    onChange={(value: string) =>
                      updateDraft('sourceKind', value)
                    }
                  >
                    <TextField.Label>
                      {t('ui_field_source_kind')}
                    </TextField.Label>
                    <TextField.Input data-testid="memory-field-source-kind" />
                  </TextField>
                </div>

                <div class="grid grid-cols-2 gap-3">
                  <TextField
                    value={draft().authorAgent}
                    onChange={(value: string) =>
                      updateDraft('authorAgent', value)
                    }
                  >
                    <TextField.Label>
                      {t('ui_field_author_agent')}
                    </TextField.Label>
                    <TextField.Input data-testid="memory-field-author-agent" />
                  </TextField>

                  <TextField
                    value={draft().provider}
                    onChange={(value: string) => updateDraft('provider', value)}
                  >
                    <TextField.Label>{t('ui_field_provider')}</TextField.Label>
                    <TextField.Input data-testid="memory-field-provider" />
                  </TextField>
                </div>

                <Checkbox
                  checked={draft().pinned}
                  onChange={(checked: boolean) =>
                    updateDraft('pinned', checked)
                  }
                >
                  <Checkbox.Control />
                  <Checkbox.Label class="text-sm text-ink">
                    {t('ui_field_pinned')}
                  </Checkbox.Label>
                </Checkbox>

                <Show when={formError()}>
                  {(msg) => (
                    <p
                      role="alert"
                      class="text-xs text-failure"
                      data-testid="memory-form-error"
                    >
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
                  onClick={() => setEditorOpen(false)}
                >
                  {t('ui_cancel')}
                </Button>
                <Button
                  type="button"
                  variant="primary"
                  loading={saving()}
                  data-testid="memory-save-btn"
                  onClick={() => handleSave(pid())}
                >
                  {saving() ? t('ui_saving') : t('ui_save')}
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
            pending={deleting()}
            title={t('ui_delete_confirm_title')}
            body={t('ui_delete_confirm_body', {
              name: deleteTarget()?.name ?? '',
            })}
            confirmLabel={t('ui_delete_record')}
            cancelLabel={t('ui_cancel')}
            onConfirm={() => handleConfirmDelete(pid())}
          />
        </Panel>
      )}
    </Show>
  );
}

export function MemorySettingsPage(props: ComponentProps): JSX.Element {
  const t = useHostTranslate(props.host);
  const injectCatalog = useHostSetting<boolean>(
    props.host,
    'inject-catalog',
    true
  );
  const agentsMayWrite = useHostSetting<boolean>(
    props.host,
    'agents-may-write',
    true
  );
  const maxChars = useHostSetting<number>(
    props.host,
    'catalog-max-chars',
    3900
  );
  const maxResults = useHostSetting<number>(props.host, 'max-results', 20);
  const [maxCharsDraft, setMaxCharsDraft] = createSignal(
    String(maxChars.value())
  );
  const [maxResultsDraft, setMaxResultsDraft] = createSignal(
    String(maxResults.value())
  );

  const saveNumberSetting = async (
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
    <Panel data-testid="project-memory-settings">
      <Panel.Header>
        <span class="text-sm font-semibold text-ink">
          {t('panel_settings')}
        </span>
      </Panel.Header>
      <Panel.Body class="flex flex-col gap-3 p-4">
        <p class="text-sm text-ink-muted">{t('help_overview')}</p>

        <Card variant="filled">
          <Card.Body class="flex flex-col gap-3">
            <ToggleSwitch
              size="md"
              label={t('setting_inject-catalog_label')}
              checked={injectCatalog.value()}
              onChange={(checked: boolean) => {
                void injectCatalog.set(checked);
              }}
            />
            <ToggleSwitch
              size="md"
              label={t('setting_agents-may-write_label')}
              checked={agentsMayWrite.value()}
              onChange={(checked: boolean) => {
                void agentsMayWrite.set(checked);
              }}
            />
            <div class="flex items-end gap-2">
              <TextField
                value={maxCharsDraft()}
                onChange={setMaxCharsDraft}
                class="flex-1"
              >
                <TextField.Label>
                  {t('setting_catalog-max-chars_label')}
                </TextField.Label>
                <TextField.Input type="number" min={500} max={3900} />
                <TextField.Description>
                  {t('setting_catalog-max-chars_help')}
                </TextField.Description>
              </TextField>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={() =>
                  void saveNumberSetting(
                    maxCharsDraft(),
                    500,
                    3900,
                    maxChars.set
                  )
                }
              >
                {t('ui_save')}
              </Button>
            </div>
            <div class="flex items-end gap-2">
              <TextField
                value={maxResultsDraft()}
                onChange={setMaxResultsDraft}
                class="flex-1"
              >
                <TextField.Label>
                  {t('setting_max-results_label')}
                </TextField.Label>
                <TextField.Input type="number" min={5} max={100} />
                <TextField.Description>
                  {t('setting_max-results_help')}
                </TextField.Description>
              </TextField>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={() =>
                  void saveNumberSetting(
                    maxResultsDraft(),
                    5,
                    100,
                    maxResults.set
                  )
                }
              >
                {t('ui_save')}
              </Button>
            </div>
          </Card.Body>
        </Card>

        <Card variant="outlined">
          <Card.Header class="pb-1">
            <span class="text-xs font-semibold text-ink">
              {t('ui_settings_instructions_heading')}
            </span>
          </Card.Header>
          <Card.Body class="pt-0">
            <p class="text-xs text-ink-muted">
              {AGENT_INSTRUCTIONS_CATALOG_TEXT}
            </p>
          </Card.Body>
        </Card>
      </Panel.Body>
    </Panel>
  );
}
