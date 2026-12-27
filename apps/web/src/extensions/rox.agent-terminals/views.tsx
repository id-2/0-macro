import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  ConfirmDialog,
  EmptyStatePanel,
  Input,
  Panel,
  Select,
  Surface,
  Tabs,
  toast,
  useHostData,
  useHostSetting,
  useHostTranslate,
  useTargetObject,
} from '@rox-one/extension-sdk/ui';
import { createMemo, createSignal, onCleanup, Show } from 'solid-js';
import {
  DEFAULT_MAX_SCROLLBACK_BYTES,
  parseTerminalSizePreset,
  sharedTerminalStore,
  TERMINAL_SIZE_PRESETS,
  type TerminalSignalKind,
  type TerminalState,
} from './model';

const SIGNAL_OPTIONS: readonly TerminalSignalKind[] = [
  'interrupt',
  'terminate',
  'kill',
];

function signalDisplayLabel(signal: TerminalSignalKind): string {
  switch (signal) {
    case 'interrupt':
      return 'SIGINT';
    case 'terminate':
      return 'SIGTERM';
    case 'kill':
      return 'SIGKILL';
  }
}

function statusBadgeVariant(
  status: TerminalState
): 'success' | 'secondary' | 'outline' {
  switch (status) {
    case 'running':
      return 'success';
    case 'exited':
      return 'secondary';
    case 'closed':
      return 'outline';
  }
}

export function TerminalTabsPanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const target = useTargetObject(() => props.target);
  const maxReadBytes = useHostSetting<number>(
    props.host,
    'max-read-bytes',
    DEFAULT_MAX_SCROLLBACK_BYTES
  );
  const defaultCols = useHostSetting<number>(props.host, 'cols', 160);
  const defaultRows = useHostSetting<number>(props.host, 'rows', 40);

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

  const [storeRevision, setStoreRevision] = createSignal(
    sharedTerminalStore.getRevision()
  );
  const unsubscribe = sharedTerminalStore.subscribe(() => {
    setStoreRevision(sharedTerminalStore.getRevision());
  });
  onCleanup(unsubscribe);

  const [selectedId, setSelectedId] = createSignal<string | null>(null);
  const [commandInput, setCommandInput] = createSignal('');
  const [sizePreset, setSizePreset] = createSignal<string>(
    `${defaultCols.value()}x${defaultRows.value()}`
  );
  const [signalKind, setSignalKind] =
    createSignal<TerminalSignalKind>('interrupt');
  const [killConfirmOpen, setKillConfirmOpen] = createSignal(false);

  const canLaunch = () => props.host.permissions.has('process.launch');
  const profileId = () => props.host.context.profileId;
  const sessionId = () =>
    sessionState.data()?.ref.id ??
    (target.type() === 'agent-session' ? target.id() : undefined);

  const visibleTerminals = createMemo(() => {
    storeRevision();
    return sharedTerminalStore.listForProfile(profileId(), sessionId());
  });

  const current = createMemo(() => {
    const list = visibleTerminals();
    return list.find((tab) => tab.terminalId === selectedId()) ?? list[0];
  });

  const tabOptions = createMemo(() =>
    visibleTerminals().map((tab) => ({
      value: tab.terminalId,
      label: tab.name,
      dot: tab.status === 'running' ? true : undefined,
    }))
  );

  const statusLabel = (status: TerminalState): string => {
    switch (status) {
      case 'running':
        return t('badge_status_running');
      case 'exited':
        return t('badge_status_exited');
      case 'closed':
        return t('badge_status_closed');
    }
  };

  const handleTakeOver = () => {
    const tab = current();
    if (!tab) return;
    const updated = sharedTerminalStore.takeOver(profileId(), tab.terminalId);
    if (!updated) {
      toast.failure(t('error_not_found'));
      return;
    }
    toast.alert(t('error_taken_over'));
  };

  const handleStop = () => {
    const tab = current();
    if (!tab) return;
    const updated = sharedTerminalStore.stop(profileId(), tab.terminalId);
    if (!updated) {
      toast.failure(t('error_not_found'));
      return;
    }
    toast.success(t('toast_stopped'));
  };

  const handleSendInput = () => {
    const tab = current();
    const text = commandInput();
    if (!tab || text.length === 0) return;
    const updated = sharedTerminalStore.sendInput(
      profileId(),
      tab.terminalId,
      text
    );
    if (!updated) {
      toast.failure(t('error_not_found'));
      return;
    }
    setCommandInput('');
    toast.success(t('toast_input_sent'));
  };

  const handleResize = () => {
    const tab = current();
    if (!tab) return;
    const { cols, rows } = parseTerminalSizePreset(sizePreset());
    const updated = sharedTerminalStore.resize(
      profileId(),
      tab.terminalId,
      cols,
      rows
    );
    if (!updated) {
      toast.failure(t('error_not_found'));
      return;
    }
    toast.success(t('toast_resized', { cols, rows }));
  };

  const handleSignal = (kind: TerminalSignalKind) => {
    const tab = current();
    if (!tab) return;
    const updated = sharedTerminalStore.signal(
      profileId(),
      tab.terminalId,
      kind
    );
    if (!updated) {
      toast.failure(t('error_not_found'));
      return;
    }
    toast.success(t('toast_signal_sent', { signal: signalDisplayLabel(kind) }));
  };

  return (
    <Panel aria-label={t('panel_terminals')}>
      <Panel.Header class="justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <h3 class="truncate text-sm font-medium text-ink">
            {t('panel_terminals')}
          </h3>
          <Badge variant="outline" size="xs">
            {visibleTerminals().length}
          </Badge>
        </div>
        <span class="truncate text-xs text-ink-muted">
          {t('help_passwords')}
        </span>
      </Panel.Header>

      <Show when={visibleTerminals().length > 0}>
        <Panel.Toolbar class="flex-wrap justify-between gap-2">
          <Tabs
            aria-label={t('panel_terminals')}
            options={tabOptions()}
            value={current()?.terminalId}
            onChange={(value: string) => setSelectedId(value)}
            size="sm"
            wrap
          />
          <Show when={current()}>
            {(tab) => (
              <div class="flex flex-wrap items-center gap-1.5">
                <Badge
                  variant={tab().controller === 'user' ? 'accent' : 'secondary'}
                  size="xs"
                >
                  {tab().controller === 'user'
                    ? t('badge_user_control')
                    : t('badge_agent_control')}
                </Badge>
                <Badge variant={statusBadgeVariant(tab().status)} size="xs">
                  {statusLabel(tab().status)}
                </Badge>
                <Show when={tab().pid}>
                  {(pid) => (
                    <Badge variant="outline" size="xs">
                      {t('badge_pid', { pid: pid() })}
                    </Badge>
                  )}
                </Show>
                <Badge variant="outline" size="xs">
                  {t('badge_dimensions', {
                    cols: tab().cols ?? defaultCols.value(),
                    rows: tab().rows ?? defaultRows.value(),
                  })}
                </Badge>
              </div>
            )}
          </Show>
        </Panel.Toolbar>
      </Show>

      <Panel.Body class="flex min-h-0 flex-1 flex-col p-3">
        <Show
          when={canLaunch()}
          fallback={
            <EmptyStatePanel
              centered
              title={t('state_permission_required')}
              description={t('perm_process_launch_reason')}
            />
          }
        >
          <Show
            when={current()}
            fallback={
              <EmptyStatePanel
                centered
                title={t('state_no_terminals')}
                description={t('state_no_terminals_description')}
              />
            }
          >
            {(tab) => (
              <div class="flex min-h-0 flex-1 flex-col gap-2">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <div class="flex flex-wrap items-center gap-1.5">
                    <Button
                      type="button"
                      variant="secondary"
                      size="xs"
                      disabled={
                        tab().status !== 'running' ||
                        tab().controller === 'user'
                      }
                      onClick={handleTakeOver}
                    >
                      {t('action_take_over')}
                    </Button>
                    <Button
                      type="button"
                      variant="ghost"
                      size="xs"
                      onClick={() => {
                        sharedTerminalStore.clearOutput(
                          profileId(),
                          tab().terminalId
                        );
                      }}
                    >
                      {t('action_clear_buffer')}
                    </Button>
                    <Button
                      type="button"
                      variant="danger-ghost"
                      size="xs"
                      disabled={tab().status !== 'running'}
                      onClick={handleStop}
                    >
                      {t('action_stop')}
                    </Button>
                    <Button
                      type="button"
                      variant="danger"
                      size="xs"
                      disabled={tab().status !== 'running'}
                      onClick={() => setKillConfirmOpen(true)}
                    >
                      {t('action_kill')}
                    </Button>
                  </div>

                  <div class="flex flex-wrap items-center gap-1.5">
                    <Select<string>
                      options={[...TERMINAL_SIZE_PRESETS]}
                      value={sizePreset()}
                      onChange={(value: string | null) => {
                        if (value) setSizePreset(value);
                      }}
                      aria-label={t('label_terminal_size')}
                      class="w-28"
                    >
                      <Select.Trigger aria-label={t('label_terminal_size')}>
                        <Select.Value<string>>
                          {(state: { selectedOption: () => string }) =>
                            state.selectedOption()
                          }
                        </Select.Value>
                        <Select.Icon />
                      </Select.Trigger>
                      <Select.Content>
                        <Select.Listbox />
                      </Select.Content>
                    </Select>
                    <Button
                      type="button"
                      variant="secondary"
                      size="xs"
                      disabled={tab().status !== 'running'}
                      onClick={handleResize}
                    >
                      {t('action_resize')}
                    </Button>

                    <Select<TerminalSignalKind>
                      options={[...SIGNAL_OPTIONS]}
                      value={signalKind()}
                      optionTextValue={signalDisplayLabel}
                      onChange={(value: TerminalSignalKind | null) => {
                        if (value) setSignalKind(value);
                      }}
                      aria-label={t('label_signal')}
                      class="w-28"
                    >
                      <Select.Trigger aria-label={t('label_signal')}>
                        <Select.Value<TerminalSignalKind>>
                          {(state: {
                            selectedOption: () => TerminalSignalKind;
                          }) => signalDisplayLabel(state.selectedOption())}
                        </Select.Value>
                        <Select.Icon />
                      </Select.Trigger>
                      <Select.Content>
                        <Select.Listbox />
                      </Select.Content>
                    </Select>
                    <Button
                      type="button"
                      variant="outline"
                      size="xs"
                      disabled={tab().status !== 'running'}
                      onClick={() => {
                        const kind = signalKind();
                        if (kind === 'kill') {
                          setKillConfirmOpen(true);
                          return;
                        }
                        handleSignal(kind);
                      }}
                    >
                      {t('action_send_signal')}
                    </Button>
                  </div>
                </div>

                <Surface
                  depth={1}
                  class="flex min-h-40 flex-1 flex-col overflow-auto p-3"
                >
                  <pre
                    role="log"
                    aria-live="polite"
                    aria-label={t('label_terminal_output')}
                    class="m-0 whitespace-pre-wrap break-words font-mono text-xs leading-5 text-ink"
                  >
                    {tab().lines.join('\n')}
                  </pre>
                </Surface>

                <div class="flex items-center gap-2">
                  <Input
                    value={commandInput()}
                    placeholder={t('placeholder_terminal_input')}
                    aria-label={t('label_terminal_input')}
                    disabled={tab().status !== 'running'}
                    onInput={(e: Event & { currentTarget: HTMLInputElement }) =>
                      setCommandInput(e.currentTarget.value)
                    }
                    onKeyDown={(e: KeyboardEvent) => {
                      if (e.key === 'Enter') {
                        e.preventDefault();
                        handleSendInput();
                      }
                    }}
                  />
                  <Button
                    type="button"
                    variant="primary"
                    size="sm"
                    disabled={
                      tab().status !== 'running' || commandInput().length === 0
                    }
                    onClick={handleSendInput}
                  >
                    {t('action_send_input')}
                  </Button>
                </div>
              </div>
            )}
          </Show>
        </Show>
      </Panel.Body>

      <Show when={current()}>
        {(tab) => (
          <Panel.Footer class="justify-between gap-2 text-xs text-ink-muted">
            <span class="truncate font-mono">
              {tab().shell ?? tab().terminalId}
            </span>
            <Badge variant="outline" size="xs">
              {t('badge_buffer_usage', {
                used: tab().scrollbackBytes ?? 0,
                max: tab().maxScrollbackBytes ?? maxReadBytes.value(),
              })}
            </Badge>
          </Panel.Footer>
        )}
      </Show>

      <ConfirmDialog
        open={killConfirmOpen()}
        onOpenChange={setKillConfirmOpen}
        title={t('dialog_kill_title')}
        body={t('dialog_kill_description', {
          name: current()?.name ?? '',
        })}
        confirmLabel={t('action_confirm_kill')}
        cancelLabel={t('action_cancel')}
        tone="danger"
        onConfirm={() => {
          handleSignal('kill');
          setKillConfirmOpen(false);
        }}
      />
    </Panel>
  );
}

export function AgentTerminalsSettingsPage(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const maxTerminals = useHostSetting<number>(
    props.host,
    'max-agent-terminals',
    4
  );
  const maxReadBytes = useHostSetting<number>(
    props.host,
    'max-read-bytes',
    262144
  );
  const cols = useHostSetting<number>(props.host, 'cols', 160);
  const rows = useHostSetting<number>(props.host, 'rows', 40);

  const [maxDraft, setMaxDraft] = createSignal(String(maxTerminals.value()));
  const [readDraft, setReadDraft] = createSignal(String(maxReadBytes.value()));
  const [colsDraft, setColsDraft] = createSignal(String(cols.value()));
  const [rowsDraft, setRowsDraft] = createSignal(String(rows.value()));
  const [saving, setSaving] = createSignal(false);

  const saveSettings = async () => {
    setSaving(true);
    try {
      const nextMax = Number(maxDraft());
      const nextRead = Number(readDraft());
      const nextCols = Number(colsDraft());
      const nextRows = Number(rowsDraft());
      if (Number.isFinite(nextMax) && nextMax >= 1 && nextMax <= 16) {
        await maxTerminals.set(Math.round(nextMax));
      }
      if (
        Number.isFinite(nextRead) &&
        nextRead >= 4096 &&
        nextRead <= 1048576
      ) {
        await maxReadBytes.set(Math.round(nextRead));
      }
      if (Number.isFinite(nextCols) && nextCols >= 40 && nextCols <= 300) {
        await cols.set(Math.round(nextCols));
      }
      if (Number.isFinite(nextRows) && nextRows >= 10 && nextRows <= 120) {
        await rows.set(Math.round(nextRows));
      }
      toast.success(t('toast_settings_saved'));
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
          <Card.Body class="flex flex-col gap-3">
            <label class="flex flex-col gap-1 text-xs text-ink-muted">
              <span>{t('setting_max-agent-terminals_label')}</span>
              <Input
                type="number"
                value={maxDraft()}
                aria-label={t('setting_max-agent-terminals_label')}
                onInput={(e: Event & { currentTarget: HTMLInputElement }) =>
                  setMaxDraft(e.currentTarget.value)
                }
              />
            </label>
            <label class="flex flex-col gap-1 text-xs text-ink-muted">
              <span>{t('setting_max-read-bytes_label')}</span>
              <Input
                type="number"
                value={readDraft()}
                aria-label={t('setting_max-read-bytes_label')}
                onInput={(e: Event & { currentTarget: HTMLInputElement }) =>
                  setReadDraft(e.currentTarget.value)
                }
              />
            </label>
            <label class="flex flex-col gap-1 text-xs text-ink-muted">
              <span>{t('setting_cols_label')}</span>
              <Input
                type="number"
                value={colsDraft()}
                aria-label={t('setting_cols_label')}
                onInput={(e: Event & { currentTarget: HTMLInputElement }) =>
                  setColsDraft(e.currentTarget.value)
                }
              />
            </label>
            <label class="flex flex-col gap-1 text-xs text-ink-muted">
              <span>{t('setting_rows_label')}</span>
              <Input
                type="number"
                value={rowsDraft()}
                aria-label={t('setting_rows_label')}
                onInput={(e: Event & { currentTarget: HTMLInputElement }) =>
                  setRowsDraft(e.currentTarget.value)
                }
              />
            </label>
          </Card.Body>
          <Card.Footer class="justify-end">
            <Button
              type="button"
              variant="primary"
              size="sm"
              loading={saving()}
              onClick={() => {
                void saveSettings();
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
