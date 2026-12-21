// SolidJS views for `rox.side-chat` (D03):
// - SidePanePanel: embedded split transcript beside the main dialog with live fork, reply composer, and return control
// - SideListPanel: source session side-panel section listing and creating branched side conversations
// - SettingsPage: interactive settings for visible rows, auto-focus, max links, and permission health

import type {
  ComponentProps,
  ProjectedJournalEntry,
  SettingValue,
} from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  EmptyStatePanel,
  Input,
  Surface,
  TextField,
  ToggleSwitch,
  toast,
} from '@rox-one/extension-sdk/ui';
import {
  createEffect,
  createResource,
  createSignal,
  For,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import {
  branchIntoSideChat,
  listSideLinks,
  loadSideTranscript,
  messagesFromJournal,
  returnToMainDialog,
  type SideLink,
  sendSideReply,
} from './model';
import {
  type ActiveSidePane,
  getActiveSidePane,
  setActiveSidePane,
  subscribeRefresh,
} from './refresh';

function TranscriptColumn(props: {
  title: string;
  entries: readonly ProjectedJournalEntry[];
  emptyText: string;
  extraLines?: readonly string[];
  highlightId?: string;
}): JSX.Element {
  return (
    <Surface class="flex min-w-0 flex-col gap-2 p-2">
      <div class="flex items-center justify-between gap-2 border-b border-edge-muted pb-1">
        <span class="truncate text-xs font-medium text-ink-muted">
          {props.title}
        </span>
        <Badge variant="outline" size="xs">
          {props.entries.length + (props.extraLines?.length ?? 0)}
        </Badge>
      </div>
      <Show
        when={props.entries.length > 0 || (props.extraLines?.length ?? 0) > 0}
        fallback={<p class="text-xs text-ink-muted">{props.emptyText}</p>}
      >
        <ul class="flex flex-col gap-1.5">
          <For each={props.entries}>
            {(entry) => (
              <li
                data-entry-id={entry.entryId}
                data-branch-point={
                  props.highlightId === entry.entryId ? 'true' : undefined
                }
                class="flex flex-col gap-0.5 rounded-lg border border-edge-muted bg-surface p-2 text-xs"
              >
                <div class="flex items-center justify-between gap-1">
                  <Badge variant="secondary" size="xs">
                    {entry.kind}
                  </Badge>
                  <Show when={props.highlightId === entry.entryId}>
                    <Badge variant="accent" size="xs">
                      {entry.entryId}
                    </Badge>
                  </Show>
                </div>
                <span class="text-ink">{entry.text ?? ''}</span>
              </li>
            )}
          </For>
          <For each={props.extraLines ?? []}>
            {(line) => (
              <li class="rounded-lg border border-edge-muted bg-surface p-2 text-xs text-ink">
                {line}
              </li>
            )}
          </For>
        </ul>
      </Show>
    </Surface>
  );
}

export function SidePanePanel(props: ComponentProps): JSX.Element {
  const [pane, setPane] = createSignal<ActiveSidePane | undefined>(
    getActiveSidePane()
  );
  const [draft, setDraft] = createSignal('');
  const [sentReplies, setSentReplies] = createSignal<readonly string[]>([]);
  const [busy, setBusy] = createSignal(false);
  const [actionError, setActionError] = createSignal<string | undefined>(
    undefined
  );
  const [permTick, setPermTick] = createSignal(0);

  onCleanup(
    subscribeRefresh(() => {
      setPane(getActiveSidePane());
    })
  );
  onCleanup(
    props.host.permissions.onChange(() => {
      setPermTick((t) => t + 1);
    })
  );

  const canRead = () => {
    permTick();
    return props.host.permissions.has('sessions.read');
  };
  const canStart = () => {
    permTick();
    return props.host.permissions.has('sessions.start');
  };
  const canWrite = () => {
    permTick();
    return props.host.permissions.has('sessions.write');
  };

  const sourceId = () =>
    pane()?.sourceId ??
    (props.target?.type === 'agent-session' ? props.target.id : undefined);
  const childId = () => pane()?.childId;

  const [sourceEntries, { refetch: refetchSource }] = createResource(
    () => (canRead() ? sourceId() : undefined),
    async (id) => {
      try {
        return await loadSideTranscript(props.host, id);
      } catch {
        setActionError(props.host.ui.t('error_transcript_failed'));
        return [];
      }
    }
  );

  const [childEntries, { refetch: refetchChild }] = createResource(
    () => (canRead() ? childId() : undefined),
    async (id) => {
      try {
        return await loadSideTranscript(props.host, id);
      } catch {
        setActionError(props.host.ui.t('error_transcript_failed'));
        return [];
      }
    }
  );

  createEffect(() => {
    const active = pane();
    if (!active) {
      setSentReplies([]);
    }
  });

  async function handleStartBranch(): Promise<void> {
    const target = props.target;
    if (!target || target.type !== 'agent-session') return;
    if (!canRead() || !canStart()) {
      setActionError(props.host.ui.t('error_permission_denied'));
      return;
    }
    setBusy(true);
    setActionError(undefined);
    try {
      const entries =
        sourceEntries() ?? (await loadSideTranscript(props.host, target.id));
      const messages = messagesFromJournal(entries);
      if (messages.length === 0) {
        setActionError(props.host.ui.t('error_no_turn'));
        return;
      }
      await branchIntoSideChat(props.host, {
        source: { ...target, type: 'agent-session' },
        sourceOrigin: 'main',
        messages,
        operationId: `side-${Date.now()}`,
      });
      setPane(getActiveSidePane());
      await Promise.all([refetchSource(), refetchChild()]);
    } catch (err) {
      const code = err instanceof Error ? err.message : '';
      const key =
        code === 'PERMISSION_DENIED'
          ? 'error_permission_denied'
          : code === 'SIDE_SOURCE'
            ? 'error_side_source'
            : code === 'SUBAGENT_SOURCE'
              ? 'error_subagent_source'
              : code === 'NO_STARTED_TURN'
                ? 'error_no_turn'
                : 'error_create_failed';
      const msg = props.host.ui.t(key);
      setActionError(msg);
      toast.failure(msg);
    } finally {
      setBusy(false);
    }
  }

  async function submitReply(): Promise<void> {
    const current = pane();
    const text = draft().trim();
    if (!current || text.length === 0) return;
    if (!canWrite()) {
      setActionError(props.host.ui.t('error_permission_denied'));
      return;
    }
    setBusy(true);
    setActionError(undefined);
    try {
      await sendSideReply(
        props.host,
        current.childId,
        text,
        sentReplies().length + 1
      );
      setSentReplies((prev) => [...prev, text]);
      setDraft('');
      await refetchChild();
    } catch (err) {
      const msg = props.host.ui.t(
        err instanceof Error && err.message === 'PERMISSION_DENIED'
          ? 'error_permission_denied'
          : 'error_reply_failed'
      );
      setActionError(msg);
      toast.failure(msg);
    } finally {
      setBusy(false);
    }
  }

  function handleReturn(): void {
    returnToMainDialog();
    setPane(undefined);
    setActionError(undefined);
  }

  return (
    <section
      class="flex flex-col gap-3 p-3 text-sm text-ink"
      data-testid="side-chat-pane"
    >
      <Show when={!canRead() || !canStart()}>
        <Card variant="outlined">
          <Card.Body>
            <p role="alert" class="text-xs text-failure">
              {props.host.ui.t('error_permission_denied')}
            </p>
          </Card.Body>
        </Card>
      </Show>

      <Show when={actionError()}>
        {(err) => (
          <p role="alert" class="text-xs text-failure">
            {err()}
          </p>
        )}
      </Show>

      <Show
        when={pane()}
        fallback={
          <Card variant="outlined">
            <Card.Body class="flex flex-col gap-3">
              <EmptyStatePanel
                centered
                description={props.host.ui.t('ui_no_active_side')}
                primaryAction={
                  props.target?.type === 'agent-session' &&
                  canRead() &&
                  canStart()
                    ? {
                        label: props.host.ui.t('ui_start_branch'),
                        onClick: () => {
                          void handleStartBranch();
                        },
                      }
                    : undefined
                }
              />
            </Card.Body>
          </Card>
        }
      >
        {(current) => (
          <Card variant="outlined">
            <Card.Header class="border-b border-edge-muted">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <div class="flex min-w-0 flex-col gap-1">
                  <Card.Title>{current().title}</Card.Title>
                  <div class="flex flex-wrap items-center gap-1.5">
                    <Badge
                      variant="secondary"
                      size="xs"
                      data-testid="side-chat-backlink"
                    >
                      {props.host.ui.t('ui_backlink', {
                        sourceId: current().sourceId,
                        messageId: current().branchMessageId,
                      })}
                    </Badge>
                    <Show when={current().copiedTurns !== undefined}>
                      <Badge variant="outline" size="xs">
                        {props.host.ui.t('ui_copied_turns', {
                          count: current().copiedTurns ?? 0,
                        })}
                      </Badge>
                    </Show>
                  </div>
                </div>
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  onClick={handleReturn}
                >
                  {props.host.ui.t('ui_return_main')}
                </Button>
              </div>
            </Card.Header>

            <Card.Body class="flex flex-col gap-3">
              <div class="grid grid-cols-1 gap-3 md:grid-cols-2">
                <TranscriptColumn
                  title={props.host.ui.t('ui_source_transcript')}
                  entries={sourceEntries() ?? []}
                  emptyText={props.host.ui.t('ui_transcript_empty')}
                  highlightId={current().branchMessageId}
                />
                <div data-testid="side-chat-replies">
                  <TranscriptColumn
                    title={props.host.ui.t('ui_side_transcript')}
                    entries={childEntries() ?? []}
                    emptyText={props.host.ui.t('ui_transcript_empty')}
                    extraLines={sentReplies()}
                  />
                </div>
              </div>

              <Show when={!canWrite()}>
                <p role="alert" class="text-xs text-ink-muted">
                  {props.host.ui.t('ui_read_only_notice')}
                </p>
              </Show>

              <div class="flex items-end gap-2">
                <div class="min-w-0 flex-1">
                  <TextField
                    value={draft()}
                    onChange={(val: string) => setDraft(val)}
                    disabled={!canWrite() || busy()}
                  >
                    <TextField.Label class="sr-only">
                      {props.host.ui.t('ui_reply_aria')}
                    </TextField.Label>
                    <TextField.TextArea
                      aria-label={props.host.ui.t('ui_reply_aria')}
                      placeholder={props.host.ui.t('ui_reply_placeholder')}
                      autoResize
                    />
                  </TextField>
                </div>
                <Button
                  type="button"
                  variant="primary"
                  size="sm"
                  disabled={
                    !canWrite() || busy() || draft().trim().length === 0
                  }
                  onClick={() => {
                    void submitReply();
                  }}
                >
                  {props.host.ui.t('ui_send_reply')}
                </Button>
              </div>
            </Card.Body>
          </Card>
        )}
      </Show>
    </section>
  );
}

export function SideListPanel(props: ComponentProps): JSX.Element {
  const [branchError, setBranchError] = createSignal<string | undefined>(
    undefined
  );
  const [branching, setBranching] = createSignal(false);
  const sourceId = () =>
    props.target?.type === 'agent-session' ? props.target.id : undefined;
  const [links, { refetch }] = createResource(sourceId, (id) =>
    listSideLinks(props.host, id)
  );
  const limit = () => props.host.settings.get<number>('list-visible-rows') ?? 5;
  const canBranch = () =>
    props.host.permissions.has('sessions.read') &&
    props.host.permissions.has('sessions.start');

  onCleanup(
    subscribeRefresh(async (id) => {
      if (id === sourceId()) await refetch();
    })
  );

  async function openLink(link: SideLink): Promise<void> {
    setActiveSidePane({
      sourceId: link.sourceId,
      childId: link.childId,
      branchMessageId: link.branchMessageId,
      title: link.title,
      upToTurn: link.upToTurn,
      copiedTurns: link.copiedTurns,
    });
    await props.host.ui.open('side-pane');
  }

  async function handleQuickBranch(): Promise<void> {
    const target = props.target;
    if (!target || target.type !== 'agent-session') return;
    setBranchError(undefined);
    setBranching(true);
    try {
      const entries = await loadSideTranscript(props.host, target.id);
      const messages = messagesFromJournal(entries);
      await branchIntoSideChat(props.host, {
        source: { ...target, type: 'agent-session' },
        sourceOrigin: 'main',
        messages,
        operationId: `side-${Date.now()}`,
      });
      await refetch();
      await props.host.ui.open('side-pane', target);
    } catch (err) {
      const code = err instanceof Error ? err.message : '';
      const key =
        code === 'PERMISSION_DENIED'
          ? 'error_permission_denied'
          : code === 'NO_STARTED_TURN'
            ? 'error_no_turn'
            : 'error_create_failed';
      setBranchError(props.host.ui.t(key));
    } finally {
      setBranching(false);
    }
  }

  return (
    <div
      class="flex flex-col gap-2 text-sm text-ink"
      data-testid="side-chat-list"
    >
      <div class="flex items-center justify-between gap-2">
        <span class="text-xs font-medium text-ink-muted">
          {props.host.ui.t('panel_side_list')}
        </span>
        <Show when={props.target?.type === 'agent-session' && canBranch()}>
          <Button
            type="button"
            variant="secondary"
            size="xs"
            disabled={branching()}
            onClick={() => {
              void handleQuickBranch();
            }}
          >
            {props.host.ui.t('ui_start_branch')}
          </Button>
        </Show>
      </div>

      <Show when={branchError()}>
        {(err) => (
          <p role="alert" class="text-xs text-failure">
            {err()}
          </p>
        )}
      </Show>

      <Show
        when={(links() ?? []).length > 0}
        fallback={
          <EmptyStatePanel
            centered
            description={props.host.ui.t('ui_empty_list')}
          />
        }
      >
        <ul class="flex flex-col gap-1.5">
          <For each={(links() ?? []).slice(0, limit())}>
            {(link) => (
              <li>
                <Card variant="outlined">
                  <Card.Body class="flex items-center justify-between gap-2 py-2">
                    <div class="flex min-w-0 flex-col gap-0.5">
                      <span class="truncate font-medium">{link.title}</span>
                      <span class="text-xs text-ink-muted">
                        {props.host.ui.t('ui_backlink', {
                          sourceId: link.sourceId,
                          messageId: link.branchMessageId,
                        })}
                      </span>
                    </div>
                    <Button
                      type="button"
                      variant="ghost"
                      size="xs"
                      onClick={() => {
                        void openLink(link);
                      }}
                    >
                      {props.host.ui.t('ui_open_side')}
                    </Button>
                  </Card.Body>
                </Card>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </div>
  );
}

export function SettingsPage(props: ComponentProps): JSX.Element {
  const [version, setVersion] = createSignal(0);
  const [rowsInput, setRowsInput] = createSignal(
    String(props.host.settings.get<number>('list-visible-rows') ?? 5)
  );
  const [maxLinksInput, setMaxLinksInput] = createSignal(
    String(props.host.settings.get<number>('max-links-per-source') ?? 50)
  );
  const [saving, setSaving] = createSignal(false);
  const [saveError, setSaveError] = createSignal<string | undefined>(undefined);

  onCleanup(
    props.host.settings.onChange(() => {
      setVersion((v) => v + 1);
    })
  );

  const autoFocus = () => {
    version();
    return props.host.settings.get<boolean>('auto-focus-side') !== false;
  };
  const hasPerms = () => {
    version();
    return (
      props.host.permissions.has('sessions.read') &&
      props.host.permissions.has('sessions.start')
    );
  };

  async function saveSetting(key: string, value: SettingValue): Promise<void> {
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

  async function handleSaveBounds(): Promise<void> {
    const rows = Number.parseInt(rowsInput(), 10);
    const maxLinks = Number.parseInt(maxLinksInput(), 10);
    if (
      !Number.isFinite(rows) ||
      rows < 1 ||
      rows > 25 ||
      !Number.isFinite(maxLinks) ||
      maxLinks < 1 ||
      maxLinks > 100
    ) {
      setSaveError(props.host.ui.t('error_invalid_settings'));
      return;
    }
    await saveSetting('list-visible-rows', rows);
    await saveSetting('max-links-per-source', maxLinks);
  }

  return (
    <section
      class="flex flex-col gap-3 text-sm text-ink"
      data-testid="side-chat-settings"
    >
      <Card variant="outlined">
        <Card.Header>
          <div class="flex items-center justify-between gap-2">
            <Card.Title>{props.host.ui.t('panel_settings')}</Card.Title>
            <Badge variant={hasPerms() ? 'success' : 'outline'} size="xs">
              {hasPerms()
                ? props.host.ui.t('ui_diag_ok')
                : props.host.ui.t('error_permission_denied')}
            </Badge>
          </div>
          <Card.Description>
            {props.host.ui.t('help_overview')}
          </Card.Description>
        </Card.Header>

        <Card.Body class="flex flex-col gap-3">
          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink-muted">
              {props.host.ui.t('setting_list-visible-rows_label')}
            </span>
            <Input
              type="number"
              size="sm"
              min={1}
              max={25}
              value={rowsInput()}
              disabled={saving()}
              onInput={(e: InputEvent & { currentTarget: HTMLInputElement }) =>
                setRowsInput(e.currentTarget.value)
              }
            />
          </div>

          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink-muted">
              {props.host.ui.t('setting_max-links-per-source_label')}
            </span>
            <Input
              type="number"
              size="sm"
              min={1}
              max={100}
              value={maxLinksInput()}
              disabled={saving()}
              onInput={(e: InputEvent & { currentTarget: HTMLInputElement }) =>
                setMaxLinksInput(e.currentTarget.value)
              }
            />
          </div>

          <ToggleSwitch
            size="md"
            checked={autoFocus()}
            disabled={saving()}
            label={props.host.ui.t('setting_auto-focus-side_label')}
            onChange={(checked: boolean) => {
              void saveSetting('auto-focus-side', checked);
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

        <Card.Footer>
          <Button
            type="button"
            variant="secondary"
            size="sm"
            disabled={saving()}
            onClick={() => {
              void handleSaveBounds();
            }}
          >
            {props.host.ui.t('ui_save_settings')}
          </Button>
        </Card.Footer>
      </Card>
    </section>
  );
}
