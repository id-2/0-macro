// SolidJS views for `rox.agent-traces`: session waterfall side panel,
// overview rail panel, and settings page. All visible strings use `host.ui.t(...)`.
// Every rendered text field is scrubbed through `scrubText` before display.

import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import {
  findSlowestCall,
  isToolCall,
  PHASES,
  type Phase,
  turnStats,
} from './core/breakdown';
import { toOtlp, turnSnapshotHtml } from './core/export';
import { compareTurns } from './core/insights';
import { parseExtraPatterns, scrubText } from './core/redact';
import {
  getSessionTurns,
  refreshSessionTraces,
  subscribeTraceRefresh,
} from './core/store';
import { formatDuration, type Span, type Turn } from './core/trace';

export type SpanFilterKind = 'all' | 'tools' | 'subagents' | 'waits' | 'errors';

function matchesFilter(
  span: Span,
  kind: SpanFilterKind,
  query: string
): boolean {
  if (kind === 'tools' && !isToolCall(span)) return false;
  if (kind === 'subagents' && span.kind !== 'subagent') return false;
  if (kind === 'waits' && span.kind !== 'waiting') return false;
  if (kind === 'errors' && span.status !== 'failed') return false;
  if (query.trim().length > 0) {
    const q = query.trim().toLowerCase();
    const hay = `${span.name} ${span.detail} ${span.error ?? ''}`.toLowerCase();
    return hay.includes(q);
  }
  return true;
}

export function TracePanel(props: ComponentProps): JSX.Element {
  const sessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : undefined;
  const sessionTitle = () => props.target?.title ?? sessionId() ?? '';

  const [hasPermission, setHasPermission] = createSignal(
    props.host.permissions.has('sessions.read')
  );
  const [tick, setTick] = createSignal(0);
  const [filterKind, setFilterKind] = createSignal<SpanFilterKind>('all');
  const [query, setQuery] = createSignal('');
  const [selectedTurnIndex, setSelectedTurnIndex] = createSignal<number>(1);
  const [compareTurnIndex, setCompareTurnIndex] = createSignal<number | null>(
    null
  );
  const [exportedPreview, setExportedPreview] = createSignal<string | null>(
    null
  );

  const disposePerm = props.host.permissions.onChange(() => {
    setHasPermission(props.host.permissions.has('sessions.read'));
  });
  const disposeRefresh = subscribeTraceRefresh((id) => {
    if (id === sessionId()) setTick((n) => n + 1);
  });
  createEffect(() => {
    const id = sessionId();
    if (!id || !hasPermission()) return;
    refreshSessionTraces(props.host, id).catch(() => {});
  });
  onCleanup(() => {
    disposePerm();
    disposeRefresh();
  });

  const extraPatterns = createMemo(() =>
    parseExtraPatterns(props.host.settings.get<string>('redaction-patterns'))
  );

  const turns = createMemo<Turn[]>(() => {
    tick();
    const id = sessionId();
    return id ? getSessionTurns(id) : [];
  });

  const activeTurn = createMemo<Turn | undefined>(() => {
    const list = turns();
    return (
      list.find((t) => t.index === selectedTurnIndex()) ?? list[list.length - 1]
    );
  });

  const now = () => {
    const t = activeTurn();
    return t?.end ?? t?.start ?? 0;
  };

  const stats = createMemo(() => {
    const t = activeTurn();
    return t ? turnStats(t, now()) : undefined;
  });

  const slowest = createMemo(() => {
    const t = activeTurn();
    return t ? findSlowestCall(t, now()) : null;
  });

  const visibleSpans = createMemo(() => {
    const t = activeTurn();
    if (!t) return [];
    return t.spans.filter((s) => matchesFilter(s, filterKind(), query()));
  });

  const comparison = createMemo(() => {
    const a = activeTurn();
    const idx = compareTurnIndex();
    if (!a || idx === null) return undefined;
    const b = turns().find((t) => t.index === idx);
    if (!b || b.index === a.index) return undefined;
    return compareTurns(a, b, now());
  });

  const phaseLabels = (): Record<Phase, string> => ({
    waiting: props.host.ui.t('phase_waiting'),
    startup: props.host.ui.t('phase_startup'),
    compaction: props.host.ui.t('phase_compaction'),
    tools: props.host.ui.t('phase_tools'),
    subagents: props.host.ui.t('phase_subagents'),
    writing: props.host.ui.t('phase_writing'),
    thinking: props.host.ui.t('phase_thinking'),
    model: props.host.ui.t('phase_model'),
  });

  const handleExportOtlp = () => {
    const t = activeTurn();
    const id = sessionId();
    if (!t || !id) return;
    const otlp = toOtlp(
      { id, title: sessionTitle(), projectId: null, providerId: null },
      [t],
      now(),
      props.host.context.version,
      {
        extraPatterns: extraPatterns(),
        includeArguments: Boolean(
          props.host.settings.get<boolean>('export-includes-arguments')
        ),
      }
    );
    setExportedPreview(JSON.stringify(otlp, null, 2));
  };

  const handleExportHtml = () => {
    const t = activeTurn();
    if (!t) return;
    const html = turnSnapshotHtml(
      { title: sessionTitle() },
      t,
      now(),
      now(),
      phaseLabels(),
      { extraPatterns: extraPatterns() }
    );
    setExportedPreview(html);
  };

  return (
    <section
      class="flex flex-col gap-3 p-3 text-sm"
      data-testid="agent-traces-panel"
      aria-label={props.host.ui.t('aria_traces_region')}
    >
      <Show
        when={hasPermission()}
        fallback={
          <p
            class="text-sm text-ink-muted"
            role="alert"
            data-testid="agent-traces-no-permission"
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
            when={activeTurn()}
            fallback={
              <p class="text-xs text-ink-muted">
                {props.host.ui.t('ui_no_turns')}
              </p>
            }
          >
            {(turn) => (
              <div class="flex flex-col gap-2">
                <header class="flex flex-wrap items-center gap-2">
                  <select
                    class="rounded border px-2 py-1 text-xs"
                    aria-label={props.host.ui.t('aria_select_turn')}
                    value={turn().index}
                    onChange={(e) =>
                      setSelectedTurnIndex(Number(e.currentTarget.value))
                    }
                  >
                    <For each={turns()}>
                      {(item) => (
                        <option value={item.index}>
                          {props.host.ui.t('ui_turn_label', {
                            index: item.index,
                          })}
                        </option>
                      )}
                    </For>
                  </select>

                  <Show when={turns().length > 1}>
                    <select
                      class="rounded border px-2 py-1 text-xs"
                      aria-label={props.host.ui.t('aria_compare_turn')}
                      value={compareTurnIndex() ?? ''}
                      onChange={(e) =>
                        setCompareTurnIndex(
                          e.currentTarget.value
                            ? Number(e.currentTarget.value)
                            : null
                        )
                      }
                    >
                      <option value="">
                        {props.host.ui.t('ui_compare_none')}
                      </option>
                      <For each={turns()}>
                        {(item) => (
                          <option value={item.index}>
                            {props.host.ui.t('ui_turn_label', {
                              index: item.index,
                            })}
                          </option>
                        )}
                      </For>
                    </select>
                  </Show>

                  <input
                    type="search"
                    class="rounded border px-2 py-1 text-xs"
                    aria-label={props.host.ui.t('aria_filter_query')}
                    placeholder={props.host.ui.t('ui_filter_placeholder')}
                    value={query()}
                    onInput={(e) => setQuery(e.currentTarget.value)}
                  />
                </header>

                <div
                  class="flex flex-wrap gap-1"
                  role="group"
                  aria-label={props.host.ui.t('aria_filter_kind')}
                >
                  <For
                    each={
                      ['all', 'tools', 'subagents', 'waits', 'errors'] as const
                    }
                  >
                    {(kind) => (
                      <button
                        type="button"
                        class="rounded border px-2 py-0.5 text-xs"
                        aria-pressed={filterKind() === kind}
                        aria-label={props.host.ui.t(`filter_${kind}`)}
                        onClick={() => setFilterKind(kind)}
                      >
                        {props.host.ui.t(`filter_${kind}`)}
                      </button>
                    )}
                  </For>
                </div>

                <Show when={turn().timingUnavailable}>
                  <p class="text-xs text-warning-ink" role="status">
                    {props.host.ui.t('ui_timing_unavailable')}
                  </p>
                </Show>

                <Show when={slowest()}>
                  {(slow) => (
                    <div
                      class="rounded border p-2 text-xs"
                      data-testid="agent-traces-slowest"
                    >
                      <strong>{props.host.ui.t('label_slowest')}</strong>
                      {': '}
                      <span>
                        {scrubText(slow().span.name, extraPatterns()).text}
                      </span>
                      {' · '}
                      <span>{formatDuration(slow().durationMs)}</span>
                    </div>
                  )}
                </Show>

                <Show when={stats()}>
                  {(st) => (
                    <div
                      class="flex flex-wrap gap-2 text-xs text-ink-muted"
                      data-testid="agent-traces-phases"
                    >
                      <For each={PHASES.filter((p) => st().phases[p] > 0)}>
                        {(phase) => (
                          <span>
                            {props.host.ui.t(`phase_${phase}`)}{' '}
                            {formatDuration(st().phases[phase])}
                          </span>
                        )}
                      </For>
                    </div>
                  )}
                </Show>

                <ul
                  class="flex flex-col gap-1 text-xs"
                  data-testid="agent-traces-spans"
                >
                  <For each={visibleSpans()}>
                    {(span) => {
                      const duration = Math.max(
                        0,
                        (span.end ?? now()) - span.start
                      );
                      const cleanName = scrubText(
                        span.name,
                        extraPatterns()
                      ).text;
                      const cleanDetail = scrubText(
                        span.detail,
                        extraPatterns()
                      ).text;
                      const isSlowest = slowest()?.span.id === span.id;
                      return (
                        <li
                          class="flex items-center justify-between rounded border px-2 py-1"
                          data-span-id={span.id}
                          data-slowest={isSlowest ? 'true' : 'false'}
                        >
                          <span class="truncate">
                            <strong>{cleanName}</strong>
                            <Show when={cleanDetail.length > 0}>
                              {' — '}
                              <span>{cleanDetail}</span>
                            </Show>
                          </span>
                          <span class="ml-2 shrink-0 text-ink-muted">
                            {formatDuration(duration)}
                          </span>
                        </li>
                      );
                    }}
                  </For>
                </ul>

                <Show when={comparison()}>
                  {(cmp) => (
                    <div
                      class="rounded border p-2 text-xs"
                      data-testid="agent-traces-compare"
                    >
                      <strong>{props.host.ui.t('ui_compare_heading')}</strong>
                      <div>
                        {formatDuration(cmp().a.durationMs)} {' -> '}{' '}
                        {formatDuration(cmp().b.durationMs)}
                      </div>
                    </div>
                  )}
                </Show>

                <div class="flex gap-2">
                  <button
                    type="button"
                    class="rounded border px-2 py-1 text-xs"
                    data-testid="agent-traces-export-otlp"
                    aria-label={props.host.ui.t('aria_export_otlp')}
                    onClick={handleExportOtlp}
                  >
                    {props.host.ui.t('action_export_otlp')}
                  </button>
                  <button
                    type="button"
                    class="rounded border px-2 py-1 text-xs"
                    data-testid="agent-traces-export-html"
                    aria-label={props.host.ui.t('aria_export_html')}
                    onClick={handleExportHtml}
                  >
                    {props.host.ui.t('action_export_html')}
                  </button>
                </div>

                <Show when={exportedPreview()}>
                  {(preview) => (
                    <pre
                      class="max-h-40 overflow-auto rounded border p-2 text-xs"
                      data-testid="agent-traces-export-preview"
                    >
                      {preview()}
                    </pre>
                  )}
                </Show>

                <p class="text-xs text-ink-muted">
                  {props.host.ui.t('help_redaction')}
                </p>
              </div>
            )}
          </Show>
        </Show>
      </Show>
    </section>
  );
}

export function TracesOverviewPanel(props: ComponentProps): JSX.Element {
  return (
    <section
      class="flex flex-col gap-2 p-3 text-sm"
      data-testid="agent-traces-overview"
      aria-label={props.host.ui.t('aria_overview_region')}
    >
      <p class="text-xs text-ink-muted">
        {props.host.ui.t('ui_open_session_first')}
      </p>
      <p class="text-xs text-ink-muted">{props.host.ui.t('help_redaction')}</p>
    </section>
  );
}

export function SettingsPage(props: ComponentProps): JSX.Element {
  const autoExport = () =>
    Boolean(props.host.settings.get<boolean>('auto-export'));
  const hasNetwork = () => props.host.permissions.has('network.connect');

  return (
    <section
      class="flex flex-col gap-2 p-3 text-sm"
      data-testid="agent-traces-settings"
      aria-label={props.host.ui.t('aria_settings_region')}
    >
      <p class="text-xs text-ink-muted">{props.host.ui.t('help_redaction')}</p>
      <Show when={autoExport() && !hasNetwork()}>
        <p class="text-xs text-warning-ink" role="alert">
          {props.host.ui.t('error_export_blocked')}
        </p>
      </Show>
    </section>
  );
}
