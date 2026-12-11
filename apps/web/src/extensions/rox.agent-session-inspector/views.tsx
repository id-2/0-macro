// SolidJS views for `rox.agent-session-inspector`: side panel with Events &
// Statistics tabs, type filter, failure locator, scrubbed JSON export, and settings page.
// Every user-visible string (including aria-label and errors) goes through `host.ui.t(...)`.

import type { ComponentProps } from '@macro-inc/extension-sdk';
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
import { parseExtraRedactionPatterns } from './core/redact';
import {
  getEphemeralSessionLog,
  loadInspectorPreferences,
  saveInspectorPreferences,
  subscribeInspectorRefresh,
} from './core/store';

export function InspectorPanel(props: ComponentProps): JSX.Element {
  const sessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : undefined;

  const [hasPermission, setHasPermission] = createSignal(
    props.host.permissions.has('sessions.read')
  );
  const [view, setView] = createSignal<'events' | 'statistics'>('events');
  const [typeFilter, setTypeFilter] = createSignal('');
  const [failuresOnly, setFailuresOnly] = createSignal(false);
  const [selectedEvent, setSelectedEvent] =
    createSignal<InspectorEventRow | null>(null);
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
    return filterEvents(data.events, typeFilter(), failuresOnly());
  });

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

  return (
    <section
      class="flex flex-col gap-3 p-3 text-sm"
      data-testid="session-inspector-panel"
      aria-label={props.host.ui.t('aria_inspector_region')}
    >
      <Show
        when={hasPermission()}
        fallback={
          <p
            class="text-sm text-ink-muted"
            role="alert"
            data-testid="inspector-no-permission"
          >
            {props.host.ui.t('error_no_permission')}
          </p>
        }
      >
        <Show
          when={sessionId()}
          fallback={
            <p class="text-xs text-ink-muted">
              {props.host.ui.t('ui_open_session_first')}
            </p>
          }
        >
          <Show
            when={!accessError()}
            fallback={
              <p
                class="text-sm text-failure-ink"
                role="alert"
                data-testid="inspector-access-error"
              >
                {accessError()}
              </p>
            }
          >
            <header class="flex flex-wrap items-center gap-2">
              <div
                class="flex gap-1"
                role="tablist"
                aria-label={props.host.ui.t('aria_view_tabs')}
              >
                <button
                  type="button"
                  role="tab"
                  class="rounded border px-2 py-1 text-xs"
                  aria-selected={view() === 'events'}
                  aria-label={props.host.ui.t('aria_tab_events')}
                  data-testid="inspector-tab-events"
                  onClick={async () => {
                    await switchView('events');
                  }}
                >
                  {props.host.ui.t('view_events')}
                </button>
                <button
                  type="button"
                  role="tab"
                  class="rounded border px-2 py-1 text-xs"
                  aria-selected={view() === 'statistics'}
                  aria-label={props.host.ui.t('aria_tab_statistics')}
                  data-testid="inspector-tab-statistics"
                  onClick={async () => {
                    await switchView('statistics');
                  }}
                >
                  {props.host.ui.t('view_statistics')}
                </button>
              </div>

              <button
                type="button"
                class="rounded border px-2 py-1 text-xs"
                data-testid="inspector-locate-failure"
                aria-label={props.host.ui.t('aria_locate_failure')}
                onClick={handleLocateFailure}
              >
                {props.host.ui.t('action_locate_failure')}
              </button>

              <button
                type="button"
                class="ml-auto rounded border px-2 py-1 text-xs"
                data-testid="inspector-export-btn"
                aria-label={props.host.ui.t('aria_export_diagnostics')}
                onClick={handleExport}
              >
                {props.host.ui.t('action_export')}
              </button>
            </header>

            <Show when={view() === 'events'}>
              <div
                class="flex flex-col gap-2"
                data-testid="inspector-events-view"
              >
                <div class="flex items-center gap-2">
                  <input
                    type="search"
                    class="flex-1 rounded border px-2 py-1 text-xs"
                    data-testid="inspector-type-filter"
                    aria-label={props.host.ui.t('filter_type')}
                    placeholder={props.host.ui.t('filter_type')}
                    value={typeFilter()}
                    onInput={(e) => setTypeFilter(e.currentTarget.value)}
                  />
                  <button
                    type="button"
                    class="rounded border px-2 py-1 text-xs"
                    aria-pressed={failuresOnly()}
                    aria-label={props.host.ui.t('aria_failures_only')}
                    onClick={() => setFailuresOnly((v) => !v)}
                  >
                    {props.host.ui.t('filter_failures_only')}
                  </button>
                </div>

                <Show
                  when={filteredEvents().length > 0}
                  fallback={
                    <p class="text-xs text-ink-muted">
                      {props.host.ui.t('ui_no_events')}
                    </p>
                  }
                >
                  <ul
                    class="flex flex-col gap-1 text-xs"
                    data-testid="inspector-event-list"
                  >
                    <For each={filteredEvents()}>
                      {(row) => (
                        <li
                          class="rounded border px-2 py-1"
                          data-event-id={row.eventId}
                          data-status={row.status}
                        >
                          <button
                            type="button"
                            class="flex w-full items-center justify-between text-left"
                            aria-label={props.host.ui.t('aria_select_event', {
                              turn: row.turn,
                              step: row.step,
                              type: row.type,
                            })}
                            onClick={() => setSelectedEvent(row)}
                          >
                            <span>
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
                                <span>{row.toolName}</span>
                              </Show>
                            </span>
                            <span class="text-ink-muted">
                              {props.host.ui.t(`status_${row.status}`)}
                            </span>
                          </button>
                        </li>
                      )}
                    </For>
                  </ul>
                </Show>

                <Show when={selectedEvent()}>
                  {(ev) => (
                    <aside
                      class="flex flex-col gap-1 rounded border p-2 text-xs"
                      data-testid="inspector-event-detail"
                      aria-label={props.host.ui.t('aria_event_detail')}
                    >
                      <div class="font-medium">
                        {props.host.ui.t('ui_ancestry', {
                          turn: ev().turn,
                          step: ev().step,
                        })}
                      </div>
                      <div>{ev().type}</div>
                      <Show when={ev().summary.length > 0}>
                        <p class="whitespace-pre-wrap">{ev().summary}</p>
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
                    </aside>
                  )}
                </Show>
              </div>
            </Show>

            <Show when={view() === 'statistics'}>
              <div
                class="overflow-auto"
                data-testid="inspector-statistics-view"
              >
                <table
                  class="w-full text-left text-xs"
                  aria-label={props.host.ui.t('aria_stats_table')}
                >
                  <thead>
                    <tr>
                      <th scope="col">{props.host.ui.t('col_turn')}</th>
                      <th scope="col">{props.host.ui.t('col_steps')}</th>
                      <th scope="col">{props.host.ui.t('col_tokens')}</th>
                      <th scope="col">{props.host.ui.t('col_cache')}</th>
                      <th scope="col">{props.host.ui.t('col_first_token')}</th>
                      <th scope="col">{props.host.ui.t('col_model_ms')}</th>
                      <th scope="col">{props.host.ui.t('col_tool_ms')}</th>
                      <th scope="col">{props.host.ui.t('col_errors')}</th>
                    </tr>
                  </thead>
                  <tbody>
                    <For each={inspection()?.statistics.turns ?? []}>
                      {(row) => (
                        <tr data-stat-turn={row.turn}>
                          <td>{row.turn}</td>
                          <td>{row.stepCount}</td>
                          <td>{row.inputTokens + row.outputTokens}</td>
                          <td>{Math.round(row.cacheHitRatio * 100)}%</td>
                          <td>{row.firstTokenMs ?? 0}ms</td>
                          <td>{row.modelTimeMs}ms</td>
                          <td>{row.toolTimeMs}ms</td>
                          <td>{row.errors}</td>
                        </tr>
                      )}
                    </For>
                  </tbody>
                </table>
              </div>
            </Show>

            <Show when={exportJson()}>
              {(json) => (
                <pre
                  class="max-h-40 overflow-auto rounded border p-2 text-xs"
                  data-testid="inspector-export-preview"
                >
                  {json()}
                </pre>
              )}
            </Show>

            <p class="text-xs text-ink-muted">
              {props.host.ui.t('help_redaction')}
            </p>
          </Show>
        </Show>
      </Show>
    </section>
  );
}

export function SettingsPage(props: ComponentProps): JSX.Element {
  const defaultView = () =>
    props.host.settings.get<string>('default-view') ?? 'events';
  return (
    <section
      class="flex flex-col gap-2 p-3 text-sm"
      data-testid="session-inspector-settings"
      aria-label={props.host.ui.t('aria_settings_region')}
    >
      <p class="text-xs text-ink-muted">{props.host.ui.t('help_redaction')}</p>
      <div class="text-xs">
        {props.host.ui.t('setting_default-view_label')}
        {': '}
        <strong>
          {defaultView() === 'statistics'
            ? props.host.ui.t('view_statistics')
            : props.host.ui.t('view_events')}
        </strong>
      </div>
    </section>
  );
}
