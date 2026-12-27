// SolidJS views for `rox.agent-session-inspector`: redacted event timeline,
// filterable event kind/status/search controls, SplitPanel + Dialog payload
// detail drawer, per-turn statistics, scrubbed JSON export, and settings page.
// All controls come from `@rox-one/extension-sdk/ui`; all visible copy uses `host.ui.t(...)`.

import type { ComponentProps } from '@rox-one/extension-sdk';
import { getExtensionUiKit } from '@rox-one/extension-sdk/ui';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import { buildDiagnosticsExport } from './core/export';
import {
  filterEvents,
  type InspectorEventRow,
  loadAccessibleInspection,
  locateFailure,
  type SessionInspection,
} from './core/model';
import { parseExtraRedactionPatterns, redactString } from './core/redact';
import {
  getEphemeralSessionLog,
  loadInspectorPreferences,
  saveInspectorPreferences,
  subscribeInspectorRefresh,
} from './core/store';

type EventStatusFilter = 'all' | 'ok' | 'running' | 'failed' | 'cancelled';

interface SelectOption<T extends string = string> {
  readonly value: T;
  readonly label: string;
}

function statusBadgeClass(
  status: InspectorEventRow['status']
): string | undefined {
  if (status === 'failed')
    return 'border-failure/40 bg-failure/10 text-failure-ink';
  if (status === 'cancelled')
    return 'border-warning/40 bg-warning/10 text-warning-ink';
  return undefined;
}

function findInvalidPatterns(raw: string): string[] {
  const invalid: string[] = [];
  const items = raw
    .split(/[\n,]/)
    .map((s) => s.trim())
    .filter((s) => s.length > 0 && s.length <= 200);
  for (const item of items) {
    try {
      new RegExp(item, 'g');
    } catch {
      invalid.push(item);
    }
  }
  return invalid;
}

export function InspectorPanel(props: ComponentProps): JSX.Element {
  const {
    Badge,
    Button,
    Card,
    CountBadge,
    Dialog,
    EmptyStatePanel,
    Input,
    Panel,
    Select,
    SplitPanel,
    TabSelector,
    ToggleSwitch,
  } = getExtensionUiKit();
  const sessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : undefined;

  const [hasPermission, setHasPermission] = createSignal(
    props.host.permissions.has('sessions.read')
  );
  const [view, setView] = createSignal<'events' | 'statistics'>('events');
  const [typeFilter, setTypeFilter] = createSignal('');
  const [searchQuery, setSearchQuery] = createSignal('');
  const [statusFilter, setStatusFilter] =
    createSignal<EventStatusFilter>('all');
  const [failuresOnly, setFailuresOnly] = createSignal(false);
  const [selectedEvent, setSelectedEvent] =
    createSignal<InspectorEventRow | null>(null);
  const [drawerOpen, setDrawerOpen] = createSignal(false);
  const [inspection, setInspection] = createSignal<SessionInspection | null>(
    null
  );
  const [accessError, setAccessError] = createSignal<string | null>(null);
  const [exportJson, setExportJson] = createSignal<string | null>(null);
  const [tick, setTick] = createSignal(0);

  const extraPatterns = createMemo(() =>
    parseExtraRedactionPatterns(
      props.host.settings.get<string>('extra-redaction-patterns')
    )
  );

  const disposePerm = props.host.permissions.onChange(() => {
    setHasPermission(props.host.permissions.has('sessions.read'));
  });
  const disposeRefresh = subscribeInspectorRefresh((id) => {
    if (id === sessionId()) setTick((n) => n + 1);
  });
  onCleanup(() => {
    disposePerm();
    disposeRefresh();
  });

  createEffect(() => {
    const load = async () => {
      const prefs = await loadInspectorPreferences(props.host);
      if (props.host.context.signal.aborted) return;
      setView(prefs.view);
      setTypeFilter(prefs.typeFilter);
    };
    load().catch(() => {});
  });

  createEffect(() => {
    tick();
    const id = sessionId();
    const permitted = hasPermission();
    if (!id || !permitted) {
      setInspection(null);
      return;
    }
    const load = async () => {
      const res = await loadAccessibleInspection(
        props.host,
        id,
        async (sid) => getEphemeralSessionLog(sid),
        extraPatterns()
      );
      if (props.host.context.signal.aborted) return;
      if (!res.ok) {
        setInspection(null);
        setAccessError(
          res.code === 'permission_denied'
            ? props.host.ui.t('error_no_permission')
            : props.host.ui.t('error_no_access')
        );
        return;
      }
      setAccessError(null);
      setInspection(res.data);
    };
    load().catch(() => {});
  });

  const filteredEvents = createMemo(() => {
    const data = inspection();
    if (!data) return [];
    return filterEvents(data.events, typeFilter(), failuresOnly(), {
      query: searchQuery(),
      status: statusFilter(),
    });
  });

  const sanitizedEventPayload = createMemo(() => {
    const ev = selectedEvent();
    if (!ev) return '';
    return redactString(JSON.stringify(ev, null, 2), extraPatterns()).text;
  });

  const statusOptions = createMemo<SelectOption<EventStatusFilter>[]>(() => [
    { value: 'all', label: props.host.ui.t('status_all') },
    { value: 'ok', label: props.host.ui.t('status_ok') },
    { value: 'running', label: props.host.ui.t('status_running') },
    { value: 'failed', label: props.host.ui.t('status_failed') },
    { value: 'cancelled', label: props.host.ui.t('status_cancelled') },
  ]);

  const switchView = async (next: 'events' | 'statistics') => {
    setView(next);
    await saveInspectorPreferences(props.host, {
      view: next,
      typeFilter: typeFilter(),
    });
  };

  const handleLocateFailure = () => {
    const data = inspection();
    if (!data) return;
    const found = locateFailure(data.events, typeFilter());
    if (found) {
      setView('events');
      setSelectedEvent(found.event);
    }
  };

  const handleExport = () => {
    const data = inspection();
    if (!data) return;
    const json = buildDiagnosticsExport(
      data,
      new Date().toISOString(),
      extraPatterns()
    );
    setExportJson(json);
  };

  const handleCopyExport = async () => {
    const json = exportJson();
    if (!json) return;
    try {
      await navigator.clipboard?.writeText(json);
      props.host.ui.toast('toast_export_copied');
    } catch {
      // Clipboard may be unavailable in headless environments.
    }
  };

  return (
    <Panel
      class="text-sm text-ink"
      data-testid="session-inspector-panel"
      aria-label={props.host.ui.t('aria_inspector_region')}
    >
      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <Show
          when={hasPermission()}
          fallback={
            <Card variant="outlined">
              <Card.Body class="p-2.5">
                <p
                  class="text-sm text-ink-muted"
                  role="alert"
                  data-testid="inspector-no-permission"
                >
                  {props.host.ui.t('error_no_permission')}
                </p>
              </Card.Body>
            </Card>
          }
        >
          <Show
            when={sessionId()}
            fallback={
              <EmptyStatePanel
                centered
                title={props.host.ui.t('panel_inspector')}
                description={props.host.ui.t('ui_open_session_first')}
              />
            }
          >
            <Show
              when={!accessError()}
              fallback={
                <Card
                  variant="outlined"
                  class="border-failure/40 bg-failure/10"
                >
                  <Card.Body class="p-2.5">
                    <p
                      class="text-sm text-failure-ink"
                      role="alert"
                      data-testid="inspector-access-error"
                    >
                      {accessError()}
                    </p>
                  </Card.Body>
                </Card>
              }
            >
              <header class="flex flex-wrap items-center gap-2">
                <TabSelector.Root
                  value={view()}
                  onChange={(next: string) => {
                    if (next === 'events' || next === 'statistics') {
                      void switchView(next);
                    }
                  }}
                >
                  <TabSelector.List
                    aria-label={props.host.ui.t('aria_view_tabs')}
                  >
                    <TabSelector.Tab
                      value="events"
                      aria-label={props.host.ui.t('aria_tab_events')}
                      data-testid="inspector-tab-events"
                    >
                      {props.host.ui.t('view_events')}
                    </TabSelector.Tab>
                    <TabSelector.Tab
                      value="statistics"
                      aria-label={props.host.ui.t('aria_tab_statistics')}
                      data-testid="inspector-tab-statistics"
                    >
                      {props.host.ui.t('view_statistics')}
                    </TabSelector.Tab>
                  </TabSelector.List>
                </TabSelector.Root>

                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  data-testid="inspector-locate-failure"
                  aria-label={props.host.ui.t('aria_locate_failure')}
                  onClick={handleLocateFailure}
                >
                  {props.host.ui.t('action_locate_failure')}
                </Button>

                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  class="ml-auto"
                  data-testid="inspector-export-btn"
                  aria-label={props.host.ui.t('aria_export_diagnostics')}
                  onClick={handleExport}
                >
                  {props.host.ui.t('action_export')}
                </Button>
              </header>

              <Show when={view() === 'events'}>
                <div
                  class="flex flex-col gap-2"
                  data-testid="inspector-events-view"
                >
                  <div class="flex flex-wrap items-center gap-2">
                    <div class="min-w-32 flex-1">
                      <Input
                        type="search"
                        size="sm"
                        data-testid="inspector-type-filter"
                        aria-label={props.host.ui.t('filter_type')}
                        placeholder={props.host.ui.t('filter_type')}
                        value={typeFilter()}
                        onInput={(e: InputEvent) =>
                          setTypeFilter(
                            (e.currentTarget as HTMLInputElement).value
                          )
                        }
                      />
                    </div>
                    <div class="min-w-36 flex-1">
                      <Input
                        type="search"
                        size="sm"
                        data-testid="inspector-search-query"
                        aria-label={props.host.ui.t('aria_search_events')}
                        placeholder={props.host.ui.t('filter_search')}
                        value={searchQuery()}
                        onInput={(e: InputEvent) =>
                          setSearchQuery(
                            (e.currentTarget as HTMLInputElement).value
                          )
                        }
                      />
                    </div>
                    <div class="min-w-28">
                      <Select<SelectOption<EventStatusFilter>>
                        options={statusOptions()}
                        optionValue="value"
                        optionTextValue="label"
                        value={
                          statusOptions().find(
                            (opt) => opt.value === statusFilter()
                          ) ?? statusOptions()[0]
                        }
                        onChange={(
                          opt: SelectOption<EventStatusFilter> | null
                        ) => {
                          if (opt) setStatusFilter(opt.value);
                        }}
                        aria-label={props.host.ui.t('aria_status_filter')}
                        itemComponent={(itemProps: {
                          item: { rawValue: SelectOption<EventStatusFilter> };
                        }) => (
                          <Select.Item item={itemProps.item}>
                            <Select.ItemLabel>
                              {itemProps.item.rawValue.label}
                            </Select.ItemLabel>
                            <Select.ItemIndicator />
                          </Select.Item>
                        )}
                      >
                        <Select.Trigger class="h-7 text-xs">
                          <Select.Value<SelectOption<EventStatusFilter>>>
                            {(state: {
                              selectedOption: () =>
                                | SelectOption<EventStatusFilter>
                                | undefined;
                            }) =>
                              state.selectedOption()?.label ??
                              props.host.ui.t('status_all')
                            }
                          </Select.Value>
                          <Select.Icon />
                        </Select.Trigger>
                        <Select.Content>
                          <Select.Listbox />
                        </Select.Content>
                      </Select>
                    </div>
                    <ToggleSwitch
                      size="sm"
                      checked={failuresOnly()}
                      onChange={(checked: boolean) => setFailuresOnly(checked)}
                      aria-label={props.host.ui.t('aria_failures_only')}
                      label={props.host.ui.t('filter_failures_only')}
                    />
                  </div>

                  <div class="flex flex-wrap items-center gap-2 text-xs text-ink-muted">
                    <Badge variant="outline" size="xs">
                      {props.host.ui.t('label_matching_events', {
                        count: filteredEvents().length,
                      })}
                    </Badge>
                    <Show when={(inspection()?.totalRedactions ?? 0) > 0}>
                      <Badge variant="secondary" size="xs">
                        {props.host.ui.t('label_redactions', {
                          count: inspection()?.totalRedactions ?? 0,
                        })}
                      </Badge>
                    </Show>
                  </div>

                  <SplitPanel class="rounded-lg border border-edge-muted">
                    <SplitPanel.Body class="flex flex-col gap-2 p-2">
                      <Show
                        when={filteredEvents().length > 0}
                        fallback={
                          <p class="text-xs text-ink-muted">
                            {props.host.ui.t('ui_no_events')}
                          </p>
                        }
                      >
                        <ul
                          class="flex flex-col gap-1.5 text-xs"
                          data-testid="inspector-event-list"
                        >
                          <For each={filteredEvents()}>
                            {(row) => (
                              <li
                                class={
                                  selectedEvent()?.eventId === row.eventId
                                    ? 'rounded-lg border border-accent bg-accent-bg/30 p-1'
                                    : 'rounded-lg border border-edge-muted bg-surface p-1'
                                }
                                data-event-id={row.eventId}
                                data-status={row.status}
                              >
                                <Button
                                  type="button"
                                  variant="row"
                                  size="sm"
                                  class="h-auto w-full justify-between px-2 py-1 text-left"
                                  aria-label={props.host.ui.t(
                                    'aria_select_event',
                                    {
                                      turn: row.turn,
                                      step: row.step,
                                      type: row.type,
                                    }
                                  )}
                                  onClick={() => setSelectedEvent(row)}
                                >
                                  <span class="min-w-0 truncate">
                                    <strong>
                                      {props.host.ui.t('ui_turn_step', {
                                        turn: row.turn,
                                        step: row.step,
                                      })}
                                    </strong>
                                    {' · '}
                                    <span>{row.type}</span>
                                    <Show when={row.toolName}>
                                      {' · '}
                                      <span class="text-ink-muted">
                                        {row.toolName}
                                      </span>
                                    </Show>
                                  </span>
                                  <span class="flex shrink-0 items-center gap-1.5">
                                    <Show when={row.redactionCount > 0}>
                                      <CountBadge
                                        count={row.redactionCount}
                                        variant="neutral"
                                      />
                                    </Show>
                                    <Badge
                                      variant={
                                        row.status === 'ok'
                                          ? 'success'
                                          : 'outline'
                                      }
                                      size="xs"
                                      class={statusBadgeClass(row.status)}
                                    >
                                      {props.host.ui.t(`status_${row.status}`)}
                                    </Badge>
                                  </span>
                                </Button>
                              </li>
                            )}
                          </For>
                        </ul>
                      </Show>

                      <Show when={selectedEvent()}>
                        {(ev) => (
                          <Card
                            variant="filled"
                            data-testid="inspector-event-detail"
                            aria-label={props.host.ui.t('aria_event_detail')}
                          >
                            <Card.Header class="pb-1">
                              <div class="flex flex-wrap items-center justify-between gap-2">
                                <Card.Title class="text-xs font-medium text-ink">
                                  {props.host.ui.t('ui_ancestry', {
                                    turn: ev().turn,
                                    step: ev().step,
                                  })}
                                </Card.Title>
                                <Button
                                  type="button"
                                  variant="outline"
                                  size="xs"
                                  data-testid="inspector-expand-payload"
                                  onClick={() => setDrawerOpen(true)}
                                >
                                  {props.host.ui.t('action_expand_detail')}
                                </Button>
                              </div>
                              <Card.Description class="flex flex-wrap gap-2 text-xs text-ink-muted tabular-nums">
                                <span>{ev().type}</span>
                                <span>
                                  {props.host.ui.t('label_event_id')}:{' '}
                                  {ev().eventId}
                                </span>
                                <span>
                                  {props.host.ui.t('label_duration')}:{' '}
                                  {ev().durationMs}ms
                                </span>
                              </Card.Description>
                            </Card.Header>
                            <Card.Body class="flex flex-col gap-1.5 p-2.5 pt-1 text-xs">
                              <Show when={ev().summary.length > 0}>
                                <p class="whitespace-pre-wrap text-ink">
                                  {ev().summary}
                                </p>
                              </Show>
                              <Show when={ev().error}>
                                {(err) => (
                                  <p
                                    class="text-failure-ink"
                                    role="alert"
                                    data-testid="inspector-selected-error"
                                  >
                                    {err()}
                                  </p>
                                )}
                              </Show>
                              <pre class="max-h-36 overflow-auto rounded-lg border border-edge-muted bg-panel p-2 text-xs text-ink">
                                {sanitizedEventPayload()}
                              </pre>
                            </Card.Body>
                          </Card>
                        )}
                      </Show>
                    </SplitPanel.Body>
                  </SplitPanel>
                </div>
              </Show>

              <Show when={view() === 'statistics'}>
                <div
                  class="flex flex-col gap-3"
                  data-testid="inspector-statistics-view"
                >
                  <Show when={inspection()?.statistics}>
                    {(st) => (
                      <Card variant="filled">
                        <Card.Body class="grid grid-cols-3 gap-2 p-2.5 text-xs tabular-nums">
                          <div>
                            <div class="text-ink-extra-muted">
                              {props.host.ui.t('label_summary_events')}
                            </div>
                            <div class="font-medium text-ink">
                              {st().totalEvents}
                            </div>
                          </div>
                          <div>
                            <div class="text-ink-extra-muted">
                              {props.host.ui.t('label_summary_errors')}
                            </div>
                            <div class="font-medium text-ink">
                              {st().totalErrors}
                            </div>
                          </div>
                          <div>
                            <div class="text-ink-extra-muted">
                              {props.host.ui.t('label_summary_tokens')}
                            </div>
                            <div class="font-medium text-ink">
                              {st().totalInputTokens + st().totalOutputTokens}
                            </div>
                          </div>
                          <div>
                            <div class="text-ink-extra-muted">
                              {props.host.ui.t('label_summary_model')}
                            </div>
                            <div class="font-medium text-ink">
                              {st().totalModelTimeMs}ms
                            </div>
                          </div>
                          <div>
                            <div class="text-ink-extra-muted">
                              {props.host.ui.t('label_summary_tools')}
                            </div>
                            <div class="font-medium text-ink">
                              {st().totalToolTimeMs}ms
                            </div>
                          </div>
                          <div>
                            <div class="text-ink-extra-muted">
                              {props.host.ui.t('label_summary_redactions')}
                            </div>
                            <div class="font-medium text-ink">
                              {inspection()?.totalRedactions ?? 0}
                            </div>
                          </div>
                        </Card.Body>
                      </Card>
                    )}
                  </Show>

                  <div class="overflow-auto rounded-lg border border-edge-muted">
                    <table
                      class="w-full text-left text-xs tabular-nums"
                      aria-label={props.host.ui.t('aria_stats_table')}
                    >
                      <thead class="border-b border-edge-divider bg-surface text-ink-muted">
                        <tr>
                          <th class="px-2 py-1.5" scope="col">
                            {props.host.ui.t('col_turn')}
                          </th>
                          <th class="px-2 py-1.5" scope="col">
                            {props.host.ui.t('col_steps')}
                          </th>
                          <th class="px-2 py-1.5" scope="col">
                            {props.host.ui.t('col_tokens')}
                          </th>
                          <th class="px-2 py-1.5" scope="col">
                            {props.host.ui.t('col_cache')}
                          </th>
                          <th class="px-2 py-1.5" scope="col">
                            {props.host.ui.t('col_first_token')}
                          </th>
                          <th class="px-2 py-1.5" scope="col">
                            {props.host.ui.t('col_model_ms')}
                          </th>
                          <th class="px-2 py-1.5" scope="col">
                            {props.host.ui.t('col_tool_ms')}
                          </th>
                          <th class="px-2 py-1.5" scope="col">
                            {props.host.ui.t('col_errors')}
                          </th>
                        </tr>
                      </thead>
                      <tbody>
                        <For each={inspection()?.statistics.turns ?? []}>
                          {(row) => (
                            <tr
                              class="border-b border-edge-divider last:border-b-0"
                              data-stat-turn={row.turn}
                            >
                              <td class="px-2 py-1.5">{row.turn}</td>
                              <td class="px-2 py-1.5">{row.stepCount}</td>
                              <td class="px-2 py-1.5">
                                {row.inputTokens + row.outputTokens}
                              </td>
                              <td class="px-2 py-1.5">
                                {Math.round(row.cacheHitRatio * 100)}%
                              </td>
                              <td class="px-2 py-1.5">
                                {row.firstTokenMs ?? 0}ms
                              </td>
                              <td class="px-2 py-1.5">{row.modelTimeMs}ms</td>
                              <td class="px-2 py-1.5">{row.toolTimeMs}ms</td>
                              <td class="px-2 py-1.5">{row.errors}</td>
                            </tr>
                          )}
                        </For>
                      </tbody>
                    </table>
                  </div>
                </div>
              </Show>

              <Show when={exportJson()}>
                {(json) => (
                  <Card variant="outlined">
                    <Card.Header class="flex-row items-center justify-between pb-1">
                      <Card.Title class="text-xs font-medium text-ink">
                        {props.host.ui.t('action_export')}
                      </Card.Title>
                      <div class="flex items-center gap-1.5">
                        <Button
                          type="button"
                          variant="ghost"
                          size="xs"
                          onClick={() => {
                            void handleCopyExport();
                          }}
                        >
                          {props.host.ui.t('action_copy_export')}
                        </Button>
                        <Button
                          type="button"
                          variant="ghost"
                          size="xs"
                          onClick={() => setExportJson(null)}
                        >
                          {props.host.ui.t('action_dismiss_export')}
                        </Button>
                      </div>
                    </Card.Header>
                    <Card.Body class="p-2.5 pt-0">
                      <pre
                        class="max-h-40 overflow-auto rounded-lg border border-edge-muted bg-panel p-2 text-xs text-ink"
                        data-testid="inspector-export-preview"
                      >
                        {json()}
                      </pre>
                    </Card.Body>
                  </Card>
                )}
              </Show>

              <Dialog
                open={drawerOpen() && selectedEvent() !== null}
                onOpenChange={setDrawerOpen}
                aria-label={props.host.ui.t('aria_payload_dialog')}
              >
                <Panel>
                  <Panel.Header class="justify-between">
                    <Dialog.Title class="text-sm font-medium text-ink">
                      {props.host.ui.t('label_sanitized_payload')}
                    </Dialog.Title>
                    <Dialog.CloseButton />
                  </Panel.Header>
                  <Panel.Body scroll class="flex flex-col gap-2 p-3 text-xs">
                    <Dialog.Description class="text-ink-muted">
                      {props.host.ui.t('help_redaction')}
                    </Dialog.Description>
                    <Show when={selectedEvent()}>
                      {(ev) => (
                        <div class="flex flex-wrap gap-2 text-ink-muted tabular-nums">
                          <span>
                            {props.host.ui.t('ui_ancestry', {
                              turn: ev().turn,
                              step: ev().step,
                            })}
                          </span>
                          <span>
                            {props.host.ui.t('label_recorded_at')}: {ev().at}
                          </span>
                        </div>
                      )}
                    </Show>
                    <pre
                      class="overflow-auto rounded-lg border border-edge-muted bg-panel p-2.5 text-xs text-ink"
                      data-testid="inspector-payload-dialog-content"
                    >
                      {sanitizedEventPayload()}
                    </pre>
                  </Panel.Body>
                  <Dialog.Footer class="justify-end">
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      onClick={() => setDrawerOpen(false)}
                    >
                      {props.host.ui.t('action_close')}
                    </Button>
                  </Dialog.Footer>
                </Panel>
              </Dialog>

              <p class="text-xs text-ink-muted">
                {props.host.ui.t('help_redaction')}
              </p>
            </Show>
          </Show>
        </Show>
      </Panel.Body>
    </Panel>
  );
}

export function SettingsPage(props: ComponentProps): JSX.Element {
  const { Button, Card, Input, Select } = getExtensionUiKit();
  const [defaultView, setDefaultView] = createSignal(
    props.host.settings.get<string>('default-view') ?? 'events'
  );
  const [patterns, setPatterns] = createSignal(
    props.host.settings.get<string>('extra-redaction-patterns') ?? ''
  );
  const invalidPatterns = createMemo(() => findInvalidPatterns(patterns()));

  const viewOptions: SelectOption<'events' | 'statistics'>[] = [
    { value: 'events', label: props.host.ui.t('view_events') },
    { value: 'statistics', label: props.host.ui.t('view_statistics') },
  ];

  const savePatterns = async () => {
    if (invalidPatterns().length > 0) return;
    await props.host.settings.set('extra-redaction-patterns', patterns());
    props.host.ui.toast('toast_settings_saved');
  };

  return (
    <section
      class="flex flex-col gap-3 p-3 text-sm text-ink"
      data-testid="session-inspector-settings"
      aria-label={props.host.ui.t('aria_settings_region')}
    >
      <p class="text-xs text-ink-muted">{props.host.ui.t('help_redaction')}</p>

      <Card variant="outlined">
        <Card.Body class="flex flex-col gap-2.5 p-3 text-xs">
          <div class="flex flex-col gap-1">
            <span class="font-medium text-ink">
              {props.host.ui.t('setting_default-view_label')}
            </span>
            <span class="text-ink-muted">
              {props.host.ui.t('setting_default-view_help')}
            </span>
            <Select<SelectOption<'events' | 'statistics'>>
              options={viewOptions}
              optionValue="value"
              optionTextValue="label"
              value={
                viewOptions.find((opt) => opt.value === defaultView()) ??
                viewOptions[0]
              }
              onChange={(opt: SelectOption<'events' | 'statistics'> | null) => {
                if (!opt) return;
                setDefaultView(opt.value);
                void props.host.settings.set('default-view', opt.value);
              }}
              aria-label={props.host.ui.t('setting_default-view_label')}
              itemComponent={(itemProps: {
                item: { rawValue: SelectOption<'events' | 'statistics'> };
              }) => (
                <Select.Item item={itemProps.item}>
                  <Select.ItemLabel>
                    {itemProps.item.rawValue.label}
                  </Select.ItemLabel>
                  <Select.ItemIndicator />
                </Select.Item>
              )}
            >
              <Select.Trigger class="h-7 text-xs">
                <Select.Value<SelectOption<'events' | 'statistics'>>>
                  {(state: {
                    selectedOption: () =>
                      | SelectOption<'events' | 'statistics'>
                      | undefined;
                  }) => state.selectedOption()?.label ?? ''}
                </Select.Value>
                <Select.Icon />
              </Select.Trigger>
              <Select.Content>
                <Select.Listbox />
              </Select.Content>
            </Select>
          </div>

          <div class="flex flex-col gap-1">
            <span class="font-medium text-ink">
              {props.host.ui.t('setting_extra-redaction-patterns_label')}
            </span>
            <span class="text-ink-muted">
              {props.host.ui.t('setting_extra-redaction-patterns_help')}
            </span>
            <div class="flex items-center gap-2">
              <Input
                type="text"
                size="sm"
                aria-label={props.host.ui.t(
                  'setting_extra-redaction-patterns_label'
                )}
                value={patterns()}
                onInput={(e: InputEvent) =>
                  setPatterns((e.currentTarget as HTMLInputElement).value)
                }
              />
              <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={invalidPatterns().length > 0}
                onClick={() => {
                  void savePatterns();
                }}
              >
                {props.host.ui.t('action_save_patterns')}
              </Button>
            </div>
            <For each={invalidPatterns()}>
              {(bad) => (
                <p class="text-xs text-failure-ink" role="alert">
                  {props.host.ui.t('error_invalid_pattern', { pattern: bad })}
                </p>
              )}
            </For>
          </div>
        </Card.Body>
      </Card>
    </section>
  );
}
