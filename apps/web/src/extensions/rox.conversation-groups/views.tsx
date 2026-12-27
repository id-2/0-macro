// SolidJS views for `rox.conversation-groups` (B08).
import type { ComponentProps, SettingValue } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  Checkbox,
  ConfirmDialog,
  CountBadge,
  EmptyStatePanel,
  Input,
  Select,
  Tabs,
  TextField,
  ToggleSwitch,
  toast,
} from '@rox-one/extension-sdk/ui';
import {
  createMemo,
  createSignal,
  For,
  onCleanup,
  onMount,
  Show,
} from 'solid-js';
import {
  assignConversationToGroup,
  type BulkReplyReport,
  buildSections,
  type ConversationItem,
  type CustomGroup,
  createCustomGroup,
  deleteCustomGroup,
  executeBulkReply,
  type GroupByMode,
  loadGroupsState,
  type PersistedGroupsState,
  renameCustomGroup,
  reorderIds,
  type SortMode,
  saveGroupsState,
  snapshotToConversationItem,
  toggleSectionCollapsed,
} from './groups';
import { consumePendingBulkSelection, subscribeGroupsRefresh } from './index';

const EMPTY_STATE: PersistedGroupsState = {
  manualOrder: [],
  customGroups: [],
  collapsedIds: [],
};

interface GroupOption {
  readonly id: string;
  readonly title: string;
}

const UNGROUPED_OPTION_ID = '__ungrouped__';

export function GroupsRail(props: ComponentProps) {
  const [settingsVersion, setSettingsVersion] = createSignal(0);
  const [conversations, setConversations] = createSignal<
    readonly ConversationItem[]
  >([]);
  const [state, setState] = createSignal<PersistedGroupsState>(EMPTY_STATE);
  const [loading, setLoading] = createSignal(false);
  const [loadError, setLoadError] = createSignal<string | undefined>(undefined);
  const [actionError, setActionError] = createSignal<string | undefined>(
    undefined
  );

  const [newGroupTitle, setNewGroupTitle] = createSignal('');
  const [renamingGroupId, setRenamingGroupId] = createSignal<
    string | undefined
  >(undefined);
  const [renameDraft, setRenameDraft] = createSignal('');
  const [pendingDeleteGroup, setPendingDeleteGroup] = createSignal<
    CustomGroup | undefined
  >(undefined);

  const [draggedId, setDraggedId] = createSignal<string | undefined>(undefined);
  const [selectedIds, setSelectedIds] = createSignal<ReadonlySet<string>>(
    new Set()
  );
  const [replyDraft, setReplyDraft] = createSignal('');
  const [sendingBulk, setSendingBulk] = createSignal(false);
  const [confirmOpen, setConfirmOpen] = createSignal(false);
  const [bulkReport, setBulkReport] = createSignal<BulkReplyReport | undefined>(
    undefined
  );

  const hasRead = () => {
    settingsVersion();
    return props.host.permissions.has('sessions.read');
  };
  const hasWrite = () => {
    settingsVersion();
    return props.host.permissions.has('sessions.write');
  };
  const sortMode = () => {
    settingsVersion();
    return (
      (props.host.settings.get<string>('sort-mode') as SortMode) ?? 'recent'
    );
  };
  const groupBy = () => {
    settingsVersion();
    return (
      (props.host.settings.get<string>('group-by') as GroupByMode) ?? 'status'
    );
  };
  const confirmBulk = () => {
    settingsVersion();
    return props.host.settings.get<boolean>('confirm-bulk') !== false;
  };

  const sections = createMemo(() =>
    buildSections(conversations(), sortMode(), groupBy(), state())
  );

  const selectedTargets = createMemo(() =>
    conversations()
      .filter((c) => selectedIds().has(c.id))
      .map((c) => ({ sessionId: c.id, title: c.title }))
  );

  const groupOptions = createMemo<GroupOption[]>(() => [
    { id: UNGROUPED_OPTION_ID, title: props.host.ui.t('ui_ungrouped') },
    ...state().customGroups.map((g) => ({ id: g.id, title: g.title })),
  ]);

  function findGroupIdOf(conversationId: string): string {
    const match = state().customGroups.find((g) =>
      g.memberIds.includes(conversationId)
    );
    return match?.id ?? UNGROUPED_OPTION_ID;
  }

  function absorbPendingSelection(): void {
    const pending = consumePendingBulkSelection();
    if (pending.length === 0) return;
    setSelectedIds((prev) => {
      const next = new Set(prev);
      for (const id of pending) next.add(id);
      return next;
    });
  }

  async function refreshAll(): Promise<void> {
    absorbPendingSelection();
    setLoading(true);
    setLoadError(undefined);
    try {
      const loadedState = await loadGroupsState(props.host);
      setState(loadedState);
    } catch {
      setActionError(props.host.ui.t('error_order_not_saved'));
    }

    if (!props.host.permissions.has('sessions.read')) {
      setConversations([]);
      setLoadError(props.host.ui.t('diag_missing_sessions_read'));
      setLoading(false);
      return;
    }

    try {
      const snapshots = await props.host.data.sessions.list({ limit: 100 });
      setConversations(
        snapshots.map((snap, index) => snapshotToConversationItem(snap, index))
      );
    } catch {
      setLoadError(props.host.ui.t('error_load_conversations'));
    } finally {
      setLoading(false);
    }
  }

  async function persistState(next: PersistedGroupsState): Promise<void> {
    setActionError(undefined);
    setState(next);
    try {
      await saveGroupsState(props.host, next);
    } catch {
      const msg = props.host.ui.t('error_order_not_saved');
      setActionError(msg);
      toast.failure(msg);
    }
  }

  onMount(() => {
    void refreshAll();
  });

  onCleanup(
    subscribeGroupsRefresh(() => {
      setSettingsVersion((v) => v + 1);
      void refreshAll();
    })
  );

  onCleanup(
    props.host.settings.onChange(() => {
      setSettingsVersion((v) => v + 1);
    })
  );

  async function handleCreateGroup(): Promise<void> {
    const title = newGroupTitle().trim();
    if (title.length === 0) {
      setActionError(props.host.ui.t('error_group_name_empty'));
      return;
    }
    const next = createCustomGroup(state(), title);
    setNewGroupTitle('');
    await persistState(next);
  }

  async function handleSaveRename(groupId: string): Promise<void> {
    const title = renameDraft().trim();
    if (title.length === 0) {
      setActionError(props.host.ui.t('error_group_name_empty'));
      return;
    }
    const next = renameCustomGroup(state(), groupId, title);
    setRenamingGroupId(undefined);
    setRenameDraft('');
    await persistState(next);
  }

  async function handleConfirmDeleteGroup(): Promise<void> {
    const group = pendingDeleteGroup();
    if (!group) return;
    setPendingDeleteGroup(undefined);
    await persistState(deleteCustomGroup(state(), group.id));
  }

  async function handleToggleCollapse(sectionId: string): Promise<void> {
    await persistState(toggleSectionCollapsed(state(), sectionId));
  }

  async function handleReorderDrop(targetId: string | null): Promise<void> {
    const dragId = draggedId();
    setDraggedId(undefined);
    if (!dragId || dragId === targetId) return;
    const allIds = conversations().map((c) => c.id);
    const nextOrder = reorderIds(state().manualOrder, allIds, dragId, targetId);
    await persistState({ ...state(), manualOrder: nextOrder });
  }

  async function handleGroupDrop(groupId: string | null): Promise<void> {
    const dragId = draggedId();
    setDraggedId(undefined);
    if (!dragId) return;
    await persistState(assignConversationToGroup(state(), groupId, dragId));
  }

  async function handleMoveRelative(
    conversationId: string,
    direction: -1 | 1
  ): Promise<void> {
    const allIds = conversations().map((c) => c.id);
    const merged = reorderIds(
      state().manualOrder,
      allIds,
      conversationId,
      conversationId
    );
    const index = merged.indexOf(conversationId);
    const nextIndex = index + direction;
    if (index < 0 || nextIndex < 0 || nextIndex >= merged.length) return;
    const beforeId =
      direction < 0 ? merged[nextIndex] : (merged[nextIndex + 1] ?? null);
    const nextOrder = reorderIds(
      state().manualOrder,
      allIds,
      conversationId,
      beforeId
    );
    await persistState({ ...state(), manualOrder: nextOrder });
  }

  function toggleSelected(conversationId: string, checked: boolean): void {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (checked) {
        next.add(conversationId);
      } else {
        next.delete(conversationId);
      }
      return next;
    });
  }

  function selectAll(): void {
    setSelectedIds(new Set(conversations().map((c) => c.id)));
  }

  function clearSelection(): void {
    setSelectedIds(new Set<string>());
  }

  async function runBulkReply(): Promise<void> {
    const targets = selectedTargets();
    const message = replyDraft().trim();
    if (targets.length === 0 || message.length === 0) {
      setActionError(props.host.ui.t('error_reply_empty'));
      return;
    }
    setConfirmOpen(false);
    setActionError(undefined);
    setSendingBulk(true);
    try {
      const report = await executeBulkReply(props.host, targets, message);
      setBulkReport(report);
      if (report.sent.length > 0 && report.failed.length === 0) {
        setReplyDraft('');
      }
    } catch {
      const msg = props.host.ui.t('error_reply_empty');
      setActionError(msg);
      toast.failure(msg);
    } finally {
      setSendingBulk(false);
    }
  }

  function handleRequestBulkSend(): void {
    const targets = selectedTargets();
    if (targets.length === 0) return;
    if (replyDraft().trim().length === 0) {
      setActionError(props.host.ui.t('error_reply_empty'));
      return;
    }
    if (!hasWrite()) {
      setActionError(props.host.ui.t('error_no_permission'));
      return;
    }
    if (targets.length > 1 && confirmBulk()) {
      setConfirmOpen(true);
      return;
    }
    void runBulkReply();
  }

  return (
    <nav
      class="flex flex-col gap-3 p-3 text-sm text-ink"
      data-ext-panel="rox.conversation-groups/groups-rail"
    >
      <div class="flex items-center justify-between gap-2">
        <h3 class="font-medium text-ink">{props.host.ui.t('panel_groups')}</h3>
        <div class="flex items-center gap-1.5">
          <CountBadge count={selectedIds().size} variant="accent" />
          <Button
            type="button"
            variant="ghost"
            size="xs"
            onClick={selectAll}
            disabled={conversations().length === 0}
          >
            {props.host.ui.t('ui_select_all')}
          </Button>
          <Show when={selectedIds().size > 0}>
            <Button
              type="button"
              variant="ghost"
              size="xs"
              onClick={clearSelection}
            >
              {props.host.ui.t('ui_clear_selection')}
            </Button>
          </Show>
        </div>
      </div>

      <Show when={actionError()}>
        {(err) => (
          <p role="alert" class="text-xs text-failure">
            {err()}
          </p>
        )}
      </Show>

      <Card variant="outlined">
        <Card.Body class="flex items-center gap-2">
          <Input
            type="text"
            size="sm"
            aria-label={props.host.ui.t('ui_new_group_placeholder')}
            placeholder={props.host.ui.t('ui_new_group_placeholder')}
            value={newGroupTitle()}
            onInput={(e: InputEvent & { currentTarget: HTMLInputElement }) =>
              setNewGroupTitle(e.currentTarget.value)
            }
          />
          <Button
            type="button"
            variant="secondary"
            size="sm"
            onClick={() => {
              void handleCreateGroup();
            }}
          >
            {props.host.ui.t('ui_create_group')}
          </Button>
        </Card.Body>
      </Card>

      <Show when={!hasRead()}>
        <p role="alert" class="text-xs text-failure">
          {props.host.ui.t('diag_missing_sessions_read')}
        </p>
      </Show>

      <Show when={loadError() && hasRead()}>
        <p role="alert" class="text-xs text-failure">
          {loadError()}
        </p>
      </Show>

      <Show when={loading()}>
        <p class="text-xs text-ink-muted">
          {props.host.ui.t('ui_loading_conversations')}
        </p>
      </Show>

      <Show
        when={sections().length > 0}
        fallback={
          <EmptyStatePanel centered description={props.host.ui.t('ui_empty')} />
        }
      >
        <div class="flex flex-col gap-2">
          <For each={sections()}>
            {(section) => {
              const customGroupId = () =>
                section.id.startsWith('custom:') &&
                section.id !== 'custom:ungrouped'
                  ? section.id.slice('custom:'.length)
                  : undefined;
              const customGroup = () => {
                const gid = customGroupId();
                return gid
                  ? state().customGroups.find((g) => g.id === gid)
                  : undefined;
              };

              return (
                <Card
                  variant="outlined"
                  data-group-id={section.id}
                  data-collapsed={String(section.collapsed)}
                  onDragOver={(e: DragEvent) => {
                    if (customGroupId() || section.id === 'custom:ungrouped') {
                      e.preventDefault();
                    }
                  }}
                  onDrop={(e: DragEvent) => {
                    if (customGroupId()) {
                      e.preventDefault();
                      void handleGroupDrop(customGroupId() ?? null);
                    } else if (section.id === 'custom:ungrouped') {
                      e.preventDefault();
                      void handleGroupDrop(null);
                    }
                  }}
                >
                  <Card.Header class="flex flex-row items-center justify-between gap-2 border-b border-edge-muted py-2">
                    <Show
                      when={
                        renamingGroupId() !== customGroupId() ||
                        !customGroupId()
                      }
                      fallback={
                        <div class="flex flex-1 items-center gap-1.5">
                          <Input
                            type="text"
                            size="xs"
                            value={renameDraft()}
                            onInput={(
                              e: InputEvent & {
                                currentTarget: HTMLInputElement;
                              }
                            ) => setRenameDraft(e.currentTarget.value)}
                          />
                          <Button
                            type="button"
                            variant="secondary"
                            size="xs"
                            onClick={() => {
                              const gid = customGroupId();
                              if (gid) void handleSaveRename(gid);
                            }}
                          >
                            {props.host.ui.t('ui_save')}
                          </Button>
                          <Button
                            type="button"
                            variant="ghost"
                            size="xs"
                            onClick={() => {
                              setRenamingGroupId(undefined);
                              setRenameDraft('');
                            }}
                          >
                            {props.host.ui.t('ui_cancel')}
                          </Button>
                        </div>
                      }
                    >
                      <div class="flex min-w-0 items-center gap-1.5">
                        <span class="truncate font-medium">
                          {section.title}
                        </span>
                        <Badge variant="secondary" size="xs">
                          {section.items.length}
                        </Badge>
                      </div>
                    </Show>

                    <div class="flex shrink-0 items-center gap-1">
                      <Show when={customGroup()}>
                        {(group) => (
                          <>
                            <Button
                              type="button"
                              variant="ghost"
                              size="xs"
                              onClick={() => {
                                setRenamingGroupId(group().id);
                                setRenameDraft(group().title);
                              }}
                            >
                              {props.host.ui.t('ui_rename_group')}
                            </Button>
                            <Button
                              type="button"
                              variant="danger-ghost"
                              size="xs"
                              onClick={() => setPendingDeleteGroup(group())}
                            >
                              {props.host.ui.t('ui_delete_group')}
                            </Button>
                          </>
                        )}
                      </Show>
                      <Button
                        type="button"
                        variant="ghost"
                        size="xs"
                        onClick={() => {
                          void handleToggleCollapse(section.id);
                        }}
                      >
                        {section.collapsed
                          ? props.host.ui.t('ui_expand_section')
                          : props.host.ui.t('ui_collapse_section')}
                      </Button>
                    </div>
                  </Card.Header>

                  <Show when={!section.collapsed}>
                    <Card.Body class="flex flex-col gap-1.5 py-2">
                      <Show
                        when={section.items.length > 0}
                        fallback={
                          <p class="text-xs text-ink-muted">
                            {props.host.ui.t('ui_empty')}
                          </p>
                        }
                      >
                        <For each={section.items}>
                          {(conv) => {
                            const selectedOption = () => {
                              const currentGid = findGroupIdOf(conv.id);
                              return (
                                groupOptions().find(
                                  (opt) => opt.id === currentGid
                                ) ?? groupOptions()[0]
                              );
                            };

                            return (
                              <div
                                draggable={true}
                                data-conversation-id={conv.id}
                                class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-edge-muted px-2 py-1.5"
                                onDragStart={() => setDraggedId(conv.id)}
                                onDragEnd={() => setDraggedId(undefined)}
                                onDragOver={(e: DragEvent) =>
                                  e.preventDefault()
                                }
                                onDrop={(e: DragEvent) => {
                                  e.preventDefault();
                                  e.stopPropagation();
                                  void handleReorderDrop(conv.id);
                                }}
                              >
                                <div class="flex min-w-0 items-center gap-2">
                                  <Checkbox
                                    size="sm"
                                    checked={selectedIds().has(conv.id)}
                                    onChange={(checked: boolean) =>
                                      toggleSelected(conv.id, checked)
                                    }
                                  >
                                    <Checkbox.Control />
                                    <Checkbox.Label class="sr-only">
                                      {conv.title}
                                    </Checkbox.Label>
                                  </Checkbox>
                                  <span class="truncate font-medium">
                                    {conv.title}
                                  </span>
                                  <Badge variant="outline" size="xs">
                                    {conv.status}
                                  </Badge>
                                </div>

                                <div class="flex items-center gap-1">
                                  <Show when={sortMode() === 'manual'}>
                                    <Button
                                      type="button"
                                      variant="ghost"
                                      size="xs"
                                      onClick={() => {
                                        void handleMoveRelative(conv.id, -1);
                                      }}
                                    >
                                      {props.host.ui.t('ui_move_up')}
                                    </Button>
                                    <Button
                                      type="button"
                                      variant="ghost"
                                      size="xs"
                                      onClick={() => {
                                        void handleMoveRelative(conv.id, 1);
                                      }}
                                    >
                                      {props.host.ui.t('ui_move_down')}
                                    </Button>
                                  </Show>
                                  <Show when={state().customGroups.length > 0}>
                                    <Select
                                      options={groupOptions()}
                                      optionValue="id"
                                      optionTextValue="title"
                                      value={selectedOption()}
                                      onChange={(next: GroupOption | null) => {
                                        if (!next) return;
                                        void persistState(
                                          assignConversationToGroup(
                                            state(),
                                            next.id === UNGROUPED_OPTION_ID
                                              ? null
                                              : next.id,
                                            conv.id
                                          )
                                        );
                                      }}
                                    >
                                      <Select.Trigger class="h-6 w-28 text-xs">
                                        <Select.Value>
                                          {(sel: {
                                            selectedOption: () => GroupOption;
                                          }) => sel.selectedOption()?.title}
                                        </Select.Value>
                                        <Select.Icon />
                                      </Select.Trigger>
                                      <Select.Content portalScope="local">
                                        <Select.Listbox />
                                      </Select.Content>
                                    </Select>
                                  </Show>
                                </div>
                              </div>
                            );
                          }}
                        </For>
                      </Show>
                    </Card.Body>
                  </Show>
                </Card>
              );
            }}
          </For>
        </div>
      </Show>

      <Card variant="filled" data-testid="bulk-reply-composer">
        <Card.Header>
          <div class="flex items-center justify-between gap-2">
            <Card.Title>{props.host.ui.t('ui_bulk_reply_label')}</Card.Title>
            <Badge variant="secondary" size="xs">
              {props.host.ui.t('ui_selected_count', {
                count: selectedIds().size,
              })}
            </Badge>
          </div>
          <Show when={!hasWrite()}>
            <p role="alert" class="text-xs text-failure">
              {props.host.ui.t('diag_missing_sessions_write')}
            </p>
          </Show>
        </Card.Header>
        <Card.Body class="flex flex-col gap-2">
          <TextField
            value={replyDraft()}
            onChange={(val: string) => setReplyDraft(val)}
            disabled={!hasWrite() || sendingBulk()}
          >
            <TextField.Label class="sr-only">
              {props.host.ui.t('ui_bulk_reply_label')}
            </TextField.Label>
            <TextField.TextArea
              placeholder={props.host.ui.t('ui_bulk_reply_placeholder')}
              autoResize
            />
          </TextField>
          <div class="flex items-center justify-end gap-2">
            <Button
              type="button"
              variant="primary"
              size="sm"
              disabled={
                !hasWrite() ||
                sendingBulk() ||
                selectedIds().size === 0 ||
                replyDraft().trim().length === 0
              }
              onClick={handleRequestBulkSend}
            >
              {props.host.ui.t('ui_bulk_reply_send')}
            </Button>
          </div>
          <Show when={bulkReport()}>
            {(report) => (
              <div
                class="flex flex-col gap-1.5 border-t border-edge-muted pt-2"
                data-testid="bulk-reply-results"
              >
                <p class="text-xs font-medium text-ink-muted">
                  {props.host.ui.t('ui_bulk_reply_summary', {
                    sent: report().sent.length,
                    refused: report().refused.length,
                    failed: report().failed.length,
                  })}
                </p>
                <For each={report().items}>
                  {(item) => (
                    <div
                      class="flex items-center justify-between gap-2 text-xs"
                      data-bulk-result-id={item.sessionId}
                      data-bulk-outcome={item.outcome}
                    >
                      <span class="truncate">{item.title}</span>
                      <div class="flex items-center gap-1.5">
                        <Badge
                          size="xs"
                          variant={
                            item.outcome === 'sent' ? 'success' : 'outline'
                          }
                        >
                          {item.outcome === 'sent'
                            ? props.host.ui.t('ui_bulk_reply_status_sent')
                            : item.outcome === 'refused'
                              ? props.host.ui.t('ui_bulk_reply_status_refused')
                              : props.host.ui.t('ui_bulk_reply_status_failed')}
                        </Badge>
                        <Show when={item.reason}>
                          {(reason) => (
                            <span class="text-ink-muted">{reason()}</span>
                          )}
                        </Show>
                      </div>
                    </div>
                  )}
                </For>
              </div>
            )}
          </Show>
        </Card.Body>
      </Card>

      <ConfirmDialog
        open={confirmOpen()}
        onOpenChange={setConfirmOpen}
        title={props.host.ui.t('ui_bulk_reply_confirm_title', {
          count: selectedTargets().length,
        })}
        body={props.host.ui.t('ui_bulk_reply_confirm_body', {
          preview: replyDraft().trim().slice(0, 120),
        })}
        confirmLabel={props.host.ui.t('ui_bulk_reply_send')}
        cancelLabel={props.host.ui.t('ui_cancel')}
        pending={sendingBulk()}
        onConfirm={() => {
          void runBulkReply();
        }}
      />

      <ConfirmDialog
        open={pendingDeleteGroup() !== undefined}
        onOpenChange={(open: boolean) => {
          if (!open) setPendingDeleteGroup(undefined);
        }}
        tone="danger"
        title={props.host.ui.t('ui_delete_group')}
        body={props.host.ui.t('ui_delete_group_confirm', {
          title: pendingDeleteGroup()?.title ?? '',
        })}
        confirmLabel={props.host.ui.t('ui_delete_group')}
        cancelLabel={props.host.ui.t('ui_cancel')}
        onConfirm={() => {
          void handleConfirmDeleteGroup();
        }}
      />
    </nav>
  );
}

export function SettingsPage(props: ComponentProps) {
  const [version, setVersion] = createSignal(0);
  const [saving, setSaving] = createSignal(false);
  const [saveError, setSaveError] = createSignal<string | undefined>(undefined);

  onCleanup(
    props.host.settings.onChange(() => {
      setVersion((v) => v + 1);
    })
  );

  const sortMode = () => {
    version();
    return (
      (props.host.settings.get<string>('sort-mode') as SortMode) ?? 'recent'
    );
  };
  const groupBy = () => {
    version();
    return (
      (props.host.settings.get<string>('group-by') as GroupByMode) ?? 'status'
    );
  };
  const confirmBulk = () => {
    version();
    return props.host.settings.get<boolean>('confirm-bulk') !== false;
  };

  async function updateSetting(
    key: string,
    value: SettingValue
  ): Promise<void> {
    setSaving(true);
    setSaveError(undefined);
    try {
      await props.host.settings.set(key, value);
      setVersion((v) => v + 1);
    } catch {
      const msg = props.host.ui.t('error_settings_save_failed');
      setSaveError(msg);
      toast.failure(msg);
    } finally {
      setSaving(false);
    }
  }

  return (
    <section
      class="flex flex-col gap-3 text-sm text-ink"
      data-ext-settings="rox.conversation-groups"
    >
      <Card variant="outlined">
        <Card.Header>
          <Card.Title>{props.host.ui.t('panel_settings')}</Card.Title>
          <Card.Description>
            {props.host.ui.t('help_overview')}
          </Card.Description>
        </Card.Header>
        <Card.Body class="flex flex-col gap-3">
          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink-muted">
              {props.host.ui.t('setting_sort-mode_label')}
            </span>
            <Tabs
              aria-label={props.host.ui.t('setting_sort-mode_label')}
              size="sm"
              wrap
              value={sortMode()}
              disabled={saving()}
              options={[
                {
                  value: 'manual',
                  label: props.host.ui.t('setting_sort-mode_manual'),
                },
                {
                  value: 'recent',
                  label: props.host.ui.t('setting_sort-mode_recent'),
                },
                {
                  value: 'waiting-longest',
                  label: props.host.ui.t('setting_sort-mode_waiting'),
                },
                {
                  value: 'created',
                  label: props.host.ui.t('setting_sort-mode_created'),
                },
              ]}
              onChange={(value: SortMode) => {
                void updateSetting('sort-mode', value);
              }}
            />
          </div>

          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink-muted">
              {props.host.ui.t('setting_group-by_label')}
            </span>
            <Tabs
              aria-label={props.host.ui.t('setting_group-by_label')}
              size="sm"
              wrap
              value={groupBy()}
              disabled={saving()}
              options={[
                {
                  value: 'none',
                  label: props.host.ui.t('setting_group-by_none'),
                },
                {
                  value: 'status',
                  label: props.host.ui.t('setting_group-by_status'),
                },
                {
                  value: 'type',
                  label: props.host.ui.t('setting_group-by_type'),
                },
                {
                  value: 'custom',
                  label: props.host.ui.t('setting_group-by_custom'),
                },
              ]}
              onChange={(value: GroupByMode) => {
                void updateSetting('group-by', value);
              }}
            />
          </div>

          <ToggleSwitch
            size="md"
            checked={confirmBulk()}
            disabled={saving()}
            label={props.host.ui.t('setting_confirm-bulk_label')}
            onChange={(checked: boolean) => {
              void updateSetting('confirm-bulk', checked);
            }}
          />

          <Show when={saveError()}>
            {(err) => (
              <p role="alert" class="text-xs text-failure">
                {err()}
              </p>
            )}
          </Show>
        </Card.Body>
      </Card>
    </section>
  );
}
