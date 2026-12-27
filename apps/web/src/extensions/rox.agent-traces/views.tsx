// SolidJS views for `rox.agent-traces`: session waterfall side panel,
// multi-session overview rail panel, and interactive settings page.
// All controls come from `@rox-one/extension-sdk/ui`; all visible strings use
// `host.ui.t(...)`; every rendered text field passes through `scrubText`.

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
import {
  findSlowestCall,
  isToolCall,
  PHASES,
  type Phase,
  type TurnStats,
  turnStats,
  waitsOnUser,
} from './core/breakdown';
import { toOtlp, turnSnapshotHtml } from './core/export';
import { compareTurns } from './core/insights';
import { parseExtraPatterns, scrubText } from './core/redact';
import {
  type CachedSessionTotals,
  getSessionTurns,
  getTrackedSessionSummaries,
  loadCachedSessionSummaries,
  refreshSessionTraces,
  subscribeTraceRefresh,
} from './core/store';
import { formatDuration, type Span, type Turn } from './core/trace';

export type SpanFilterKind = 'all' | 'tools' | 'subagents' | 'waits' | 'errors';

interface SelectOption<T> {
  readonly value: T;
  readonly label: string;
}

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

function buildPhaseChartData(
  stats: TurnStats,
  phaseLabels: Record<Phase, string>,
  title: string
) {
  const nonZero = PHASES.filter((phase) => stats.phases[phase] > 0);
  if (nonZero.length === 0) return null;
  const points = nonZero.map((phase) => {
    const label = phaseLabels[phase];
    const value = Math.round(stats.phases[phase]);
    return {
      x: label,
      label,
      series: title,
      value,
      tip: `${label}: ${formatDuration(value)}`,
    };
  });
  return {
    mark: 'bar' as const,
    config: { x: 'phase', y: ['ms'], title },
    stack: false,
    title,
    scale: 'category' as const,
    categories: points.map((p) => p.label),
    series: [title],
    points,
    omitted: 0,
  };
}

function spanBarClass(span: Span, isSlowest: boolean): string {
  if (span.status === 'failed') return 'fill-failure';
  if (isSlowest) return 'fill-accent';
  if (span.kind === 'waiting') return 'fill-warning';
  if (span.kind === 'subagent' || span.kind === 'thread') return 'fill-success';
  return 'fill-ink-muted';
}

function validateEndpointUrl(raw: string): boolean {
  const trimmed = raw.trim();
  if (trimmed.length === 0) return true;
  try {
    const parsed = new URL(trimmed);
    return parsed.protocol === 'http:' || parsed.protocol === 'https:';
  } catch {
    return false;
  }
}

function findInvalidPatterns(raw: string): string[] {
  const invalid: string[] = [];
  const parts = raw
    .split(/[\n,]/)
    .map((s) => s.trim())
    .filter((s) => s.length > 0 && s.length <= 200);
  for (const part of parts) {
    try {
      new RegExp(part, 'g');
    } catch {
      invalid.push(part);
    }
  }
  return invalid;
}

function flattenedSpans(
  spans: readonly Span[]
): Array<{ span: Span; depth: number }> {
  const byParent = new Map<string | null, Span[]>();
  const knownIds = new Set(spans.map((s) => s.id));
  for (const span of spans) {
    const key =
      span.parentId && knownIds.has(span.parentId) ? span.parentId : null;
    const list = byParent.get(key) ?? [];
    list.push(span);
    byParent.set(key, list);
  }
  const ordered: Array<{ span: Span; depth: number }> = [];
  const visited = new Set<string>();
  const walk = (parentId: string | null, depth: number) => {
    for (const span of byParent.get(parentId) ?? []) {
      if (visited.has(span.id)) continue;
      visited.add(span.id);
      ordered.push({ span, depth });
      walk(span.id, depth + 1);
    }
  };
  walk(null, 0);
  return ordered;
}

export function TracePanel(props: ComponentProps): JSX.Element {
  const {
    Badge,
    Button,
    Card,
    CountBadge,
    EmptyStatePanel,
    Input,
    Panel,
    ProgressPill,
    QueryChart,
    Select,
    Tabs,
    ToggleSwitch,
  } = getExtensionUiKit();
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
  const [includeArgs, setIncludeArgs] = createSignal(
    Boolean(props.host.settings.get<boolean>('export-includes-arguments'))
  );

  const disposePerm = props.host.permissions.onChange(() => {
    setHasPermission(props.host.permissions.has('sessions.read'));
  });
  const disposeRefresh = subscribeTraceRefresh((id) => {
    if (id === sessionId()) setTick((n) => n + 1);
  });
  const disposeSettings = props.host.settings.onChange((key) => {
    if (key === 'export-includes-arguments') {
      setIncludeArgs(
        Boolean(props.host.settings.get<boolean>('export-includes-arguments'))
      );
    }
  });
  createEffect(() => {
    const id = sessionId();
    if (!id || !hasPermission()) return;
    refreshSessionTraces(props.host, id).catch(() => {});
  });
  onCleanup(() => {
    disposePerm();
    disposeRefresh();
    disposeSettings();
  });

  const extraPatterns = createMemo(() =>
    parseExtraPatterns(props.host.settings.get<string>('redaction-patterns'))
  );

  const otlpEndpoint = () =>
    (props.host.settings.get<string>('otlp-endpoint') ?? '').trim();
  const autoExport = () =>
    Boolean(props.host.settings.get<boolean>('auto-export'));
  const hasNetwork = () => props.host.permissions.has('network.connect');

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

  const topSlowestCalls = createMemo(() => {
    const t = activeTurn();
    if (!t) return [];
    const currentNow = now();
    return t.spans
      .filter((s) => isToolCall(s) && !waitsOnUser(s, t.spans, currentNow))
      .map((span) => ({
        span,
        durationMs: Math.max(0, (span.end ?? currentNow) - span.start),
      }))
      .sort((a, b) => b.durationMs - a.durationMs)
      .slice(0, 5);
  });

  const visibleSpans = createMemo(() => {
    const t = activeTurn();
    if (!t) return [];
    return t.spans.filter((s) => matchesFilter(s, filterKind(), query()));
  });

  const waterfallRows = createMemo(() => flattenedSpans(visibleSpans()));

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

  const phaseChart = createMemo(() => {
    const st = stats();
    if (!st) return null;
    return buildPhaseChartData(
      st,
      phaseLabels(),
      props.host.ui.t('label_phase_chart')
    );
  });

  const turnOptions = createMemo<SelectOption<number>[]>(() =>
    turns().map((item) => ({
      value: item.index,
      label: props.host.ui.t('ui_turn_label', { index: item.index }),
    }))
  );

  const compareOptions = createMemo<SelectOption<number | 'none'>[]>(() => [
    { value: 'none', label: props.host.ui.t('ui_compare_none') },
    ...turns().map((item) => ({
      value: item.index,
      label: props.host.ui.t('ui_turn_label', { index: item.index }),
    })),
  ]);

  const filterOptions = createMemo(() =>
    (['all', 'tools', 'subagents', 'waits', 'errors'] as const).map((kind) => ({
      value: kind,
      label: props.host.ui.t(`filter_${kind}`),
    }))
  );

  const handleToggleIncludeArgs = async (checked: boolean) => {
    setIncludeArgs(checked);
    try {
      await props.host.settings.set('export-includes-arguments', checked);
    } catch {
      // Keep local preview toggle usable even on read-only test hosts.
    }
  };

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
        includeArguments: includeArgs(),
      }
    );
    const serialized = JSON.stringify(otlp, null, 2);
    setExportedPreview(scrubText(serialized, extraPatterns()).text);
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
    setExportedPreview(scrubText(html, extraPatterns()).text);
  };

  const handleCopyExport = async () => {
    const preview = exportedPreview();
    if (!preview) return;
    try {
      await navigator.clipboard?.writeText(preview);
      props.host.ui.toast('toast_export_copied');
    } catch {
      // Clipboard may be unavailable in headless environments.
    }
  };

  return (
    <Panel
      class="text-sm text-ink"
      data-testid="agent-traces-panel"
      aria-label={props.host.ui.t('aria_traces_region')}
    >
      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <Show
          when={hasPermission()}
          fallback={
            <Card variant="outlined">
              <Card.Body>
                <p
                  class="text-sm text-ink-muted"
                  role="alert"
                  data-testid="agent-traces-no-permission"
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
                title={props.host.ui.t('panel_trace')}
                description={props.host.ui.t('ui_open_session_first')}
              />
            }
          >
            <Show
              when={activeTurn()}
              fallback={
                <EmptyStatePanel
                  centered
                  title={props.host.ui.t('panel_trace')}
                  description={props.host.ui.t('ui_no_turns')}
                />
              }
            >
              {(turn) => {
                const turnStart = () => turn().start;
                const turnEnd = () =>
                  Math.max(turn().start + 1, turn().end ?? now());
                const turnDuration = () => Math.max(1, turnEnd() - turnStart());

                return (
                  <div class="flex flex-col gap-3">
                    <div class="flex flex-wrap items-center gap-2">
                      <div class="min-w-28">
                        <Select<SelectOption<number>>
                          options={turnOptions()}
                          optionValue="value"
                          optionTextValue="label"
                          value={
                            turnOptions().find(
                              (opt) => opt.value === turn().index
                            ) ?? null
                          }
                          onChange={(opt: SelectOption<number> | null) => {
                            if (opt) setSelectedTurnIndex(opt.value);
                          }}
                          aria-label={props.host.ui.t('aria_select_turn')}
                          itemComponent={(itemProps: {
                            item: { rawValue: SelectOption<number> };
                          }) => (
                            <Select.Item item={itemProps.item}>
                              <Select.ItemLabel>
                                {itemProps.item.rawValue.label}
                              </Select.ItemLabel>
                              <Select.ItemIndicator />
                            </Select.Item>
                          )}
                        >
                          <Select.Trigger
                            class="h-7 text-xs"
                            aria-label={props.host.ui.t('aria_select_turn')}
                          >
                            <Select.Value<SelectOption<number>>>
                              {(state: {
                                selectedOption: () =>
                                  | SelectOption<number>
                                  | undefined;
                              }) =>
                                state.selectedOption()?.label ??
                                props.host.ui.t('ui_turn_label', {
                                  index: turn().index,
                                })
                              }
                            </Select.Value>
                            <Select.Icon />
                          </Select.Trigger>
                          <Select.Content>
                            <Select.Listbox />
                          </Select.Content>
                        </Select>
                      </div>

                      <Show when={turns().length > 1}>
                        <div class="min-w-32">
                          <Select<SelectOption<number | 'none'>>
                            options={compareOptions()}
                            optionValue="value"
                            optionTextValue="label"
                            value={
                              compareOptions().find(
                                (opt) =>
                                  opt.value === (compareTurnIndex() ?? 'none')
                              ) ?? compareOptions()[0]
                            }
                            onChange={(
                              opt: SelectOption<number | 'none'> | null
                            ) => {
                              if (!opt || opt.value === 'none') {
                                setCompareTurnIndex(null);
                              } else {
                                setCompareTurnIndex(opt.value);
                              }
                            }}
                            aria-label={props.host.ui.t('aria_compare_turn')}
                            itemComponent={(itemProps: {
                              item: { rawValue: SelectOption<number | 'none'> };
                            }) => (
                              <Select.Item item={itemProps.item}>
                                <Select.ItemLabel>
                                  {itemProps.item.rawValue.label}
                                </Select.ItemLabel>
                                <Select.ItemIndicator />
                              </Select.Item>
                            )}
                          >
                            <Select.Trigger
                              class="h-7 text-xs"
                              aria-label={props.host.ui.t('aria_compare_turn')}
                            >
                              <Select.Value<SelectOption<number | 'none'>>>
                                {(state: {
                                  selectedOption: () =>
                                    | SelectOption<number | 'none'>
                                    | undefined;
                                }) =>
                                  state.selectedOption()?.label ??
                                  props.host.ui.t('ui_compare_none')
                                }
                              </Select.Value>
                              <Select.Icon />
                            </Select.Trigger>
                            <Select.Content>
                              <Select.Listbox />
                            </Select.Content>
                          </Select>
                        </div>
                      </Show>

                      <div class="min-w-36 flex-1">
                        <Input
                          type="search"
                          size="sm"
                          aria-label={props.host.ui.t('aria_filter_query')}
                          placeholder={props.host.ui.t('ui_filter_placeholder')}
                          value={query()}
                          onInput={(e: InputEvent) =>
                            setQuery(
                              (e.currentTarget as HTMLInputElement).value
                            )
                          }
                        />
                      </div>
                    </div>

                    <div class="flex flex-wrap items-center gap-2">
                      <Tabs
                        aria-label={props.host.ui.t('aria_filter_kind')}
                        variant="grouped"
                        size="sm"
                        options={filterOptions()}
                        value={filterKind()}
                        onChange={(next: SpanFilterKind) => setFilterKind(next)}
                      />
                      <CountBadge
                        count={visibleSpans().length}
                        variant="neutral"
                      />
                    </div>

                    <Show when={turn().timingUnavailable}>
                      <Card
                        variant="outlined"
                        class="border-warning/40 bg-warning/10"
                      >
                        <Card.Body class="p-2">
                          <p class="text-xs text-warning-ink" role="status">
                            {props.host.ui.t('ui_timing_unavailable')}
                          </p>
                        </Card.Body>
                      </Card>
                    </Show>

                    <Show when={slowest()}>
                      {(slow) => {
                        const sharePct = () =>
                          Math.min(
                            100,
                            Math.round(
                              (slow().durationMs / turnDuration()) * 100
                            )
                          );
                        return (
                          <Card
                            variant="filled"
                            data-testid="agent-traces-slowest"
                          >
                            <Card.Body class="flex flex-col gap-2 p-2.5 text-xs">
                              <div class="flex flex-wrap items-center justify-between gap-2">
                                <div class="flex items-center gap-2">
                                  <Badge variant="accent" size="xs">
                                    {props.host.ui.t('label_slowest')}
                                  </Badge>
                                  <span class="font-medium text-ink">
                                    {
                                      scrubText(
                                        slow().span.name,
                                        extraPatterns()
                                      ).text
                                    }
                                  </span>
                                </div>
                                <ProgressPill
                                  value={slow().durationMs}
                                  max={turnDuration()}
                                  label={`${formatDuration(slow().durationMs)} (${props.host.ui.t('label_share_of_turn', { percent: sharePct() })})`}
                                  size="xs"
                                />
                              </div>

                              <Show when={topSlowestCalls().length > 1}>
                                <div class="flex flex-col gap-1 border-t border-edge-divider pt-1.5">
                                  <span class="text-ink-extra-muted">
                                    {props.host.ui.t('label_slowest_calls')}
                                  </span>
                                  <For each={topSlowestCalls()}>
                                    {(entry) => (
                                      <div class="flex items-center justify-between gap-2 text-ink-muted">
                                        <span class="truncate">
                                          {
                                            scrubText(
                                              entry.span.name,
                                              extraPatterns()
                                            ).text
                                          }
                                        </span>
                                        <span class="shrink-0 tabular-nums">
                                          {formatDuration(entry.durationMs)}
                                        </span>
                                      </div>
                                    )}
                                  </For>
                                </div>
                              </Show>
                            </Card.Body>
                          </Card>
                        );
                      }}
                    </Show>

                    <Show when={stats()}>
                      {(st) => (
                        <div
                          class="flex flex-wrap gap-1.5 text-xs text-ink-muted"
                          data-testid="agent-traces-phases"
                        >
                          <For each={PHASES.filter((p) => st().phases[p] > 0)}>
                            {(phase) => (
                              <Badge variant="outline" size="xs">
                                {props.host.ui.t(`phase_${phase}`)}{' '}
                                {formatDuration(st().phases[phase])}
                              </Badge>
                            )}
                          </For>
                        </div>
                      )}
                    </Show>

                    <Show when={phaseChart()}>
                      {(chartData) => <QueryChart data={chartData()} />}
                    </Show>

                    <Show when={waterfallRows().length > 0}>
                      <Card variant="outlined">
                        <Card.Header class="pb-1">
                          <Card.Title class="text-xs font-medium text-ink">
                            {props.host.ui.t('view_waterfall')}
                          </Card.Title>
                        </Card.Header>
                        <Card.Body class="p-2 pt-0">
                          <div
                            class="flex flex-col gap-1"
                            data-testid="agent-traces-waterfall"
                          >
                            <svg
                              role="img"
                              aria-label={props.host.ui.t('aria_waterfall')}
                              class="w-full"
                              viewBox={`0 0 600 ${Math.max(24, waterfallRows().length * 22)}`}
                            >
                              <For each={waterfallRows()}>
                                {(row, idx) => {
                                  const span = row.span;
                                  const y = idx() * 22 + 3;
                                  const labelWidth = 170;
                                  const trackX = labelWidth + 8;
                                  const trackW = 600 - trackX - 58;
                                  const startRatio = Math.max(
                                    0,
                                    Math.min(
                                      1,
                                      (span.start - turnStart()) /
                                        turnDuration()
                                    )
                                  );
                                  const endMs = span.end ?? turnEnd();
                                  const endRatio = Math.max(
                                    startRatio,
                                    Math.min(
                                      1,
                                      (endMs - turnStart()) / turnDuration()
                                    )
                                  );
                                  const x = trackX + startRatio * trackW;
                                  const width = Math.max(
                                    4,
                                    (endRatio - startRatio) * trackW
                                  );
                                  const isSlowest =
                                    slowest()?.span.id === span.id;
                                  const cleanName = scrubText(
                                    span.name,
                                    extraPatterns()
                                  ).text;
                                  const durText = formatDuration(
                                    Math.max(0, endMs - span.start)
                                  );
                                  return (
                                    <g data-waterfall-span={span.id}>
                                      <text
                                        x={Math.min(60, row.depth * 10)}
                                        y={y + 11}
                                        class="fill-ink text-[10px]"
                                      >
                                        {cleanName.slice(0, 22)}
                                      </text>
                                      <rect
                                        x={trackX}
                                        y={y}
                                        width={trackW}
                                        height={14}
                                        rx={3}
                                        class="fill-hover"
                                      />
                                      <rect
                                        x={x}
                                        y={y}
                                        width={width}
                                        height={14}
                                        rx={3}
                                        class={
                                          isSlowest
                                            ? `${spanBarClass(span, isSlowest)} stroke-ink`
                                            : spanBarClass(span, isSlowest)
                                        }
                                        stroke-width={isSlowest ? 1.5 : 0}
                                      />
                                      <text
                                        x={trackX + trackW + 6}
                                        y={y + 11}
                                        class="fill-ink-muted text-[10px]"
                                      >
                                        {durText}
                                      </text>
                                    </g>
                                  );
                                }}
                              </For>
                            </svg>
                          </div>
                        </Card.Body>
                      </Card>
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
                              class="flex items-center justify-between gap-2 rounded-lg border border-edge-muted bg-surface px-2.5 py-1.5"
                              data-span-id={span.id}
                              data-slowest={isSlowest ? 'true' : 'false'}
                            >
                              <span class="min-w-0 truncate text-ink">
                                <strong>{cleanName}</strong>
                                <Show when={cleanDetail.length > 0}>
                                  <span class="text-ink-muted">
                                    {' · '}
                                    {cleanDetail}
                                  </span>
                                </Show>
                              </span>
                              <div class="flex shrink-0 items-center gap-1.5">
                                <Show when={span.status === 'failed'}>
                                  <Badge
                                    variant="outline"
                                    size="xs"
                                    class="border-failure/40 bg-failure/10 text-failure-ink"
                                  >
                                    {props.host.ui.t('filter_errors')}
                                  </Badge>
                                </Show>
                                <span class="tabular-nums text-ink-muted">
                                  {formatDuration(duration)}
                                </span>
                              </div>
                            </li>
                          );
                        }}
                      </For>
                    </ul>

                    <Show when={comparison()}>
                      {(cmp) => (
                        <Card
                          variant="outlined"
                          data-testid="agent-traces-compare"
                        >
                          <Card.Header class="pb-1">
                            <Card.Title class="text-xs font-medium text-ink">
                              {props.host.ui.t('ui_compare_heading')}
                            </Card.Title>
                            <Card.Description class="text-xs text-ink-muted tabular-nums">
                              {formatDuration(cmp().a.durationMs)} {' -> '}{' '}
                              {formatDuration(cmp().b.durationMs)} (
                              {props.host.ui.t('ui_delta_label')}:{' '}
                              {cmp().b.durationMs >= cmp().a.durationMs
                                ? '+'
                                : '-'}
                              {formatDuration(
                                Math.abs(
                                  cmp().b.durationMs - cmp().a.durationMs
                                )
                              )}
                              )
                            </Card.Description>
                          </Card.Header>
                          <Card.Body class="flex flex-col gap-2 p-2.5 pt-1 text-xs">
                            <div class="flex flex-col gap-1">
                              <span class="font-medium text-ink-muted">
                                {props.host.ui.t('ui_phase_deltas')}
                              </span>
                              <For
                                each={cmp().phases.filter(
                                  (p) => p.a > 0 || p.b > 0
                                )}
                              >
                                {(row) => (
                                  <div class="flex items-center justify-between gap-2 tabular-nums">
                                    <span class="text-ink">
                                      {props.host.ui.t(`phase_${row.phase}`)}
                                    </span>
                                    <span class="text-ink-muted">
                                      {formatDuration(row.a)} {' -> '}{' '}
                                      {formatDuration(row.b)}
                                    </span>
                                  </div>
                                )}
                              </For>
                            </div>
                            <Show when={cmp().commands.length > 0}>
                              <div class="flex flex-col gap-1 border-t border-edge-divider pt-1.5">
                                <span class="font-medium text-ink-muted">
                                  {props.host.ui.t('ui_command_deltas')}
                                </span>
                                <For each={cmp().commands.slice(0, 6)}>
                                  {(cmd) => (
                                    <div class="flex items-center justify-between gap-2 tabular-nums">
                                      <span class="truncate text-ink">
                                        {
                                          scrubText(
                                            cmd.signature,
                                            extraPatterns()
                                          ).text
                                        }
                                      </span>
                                      <span class="shrink-0 text-ink-muted">
                                        {formatDuration(cmd.a.totalMs)} {' -> '}{' '}
                                        {formatDuration(cmd.b.totalMs)}
                                      </span>
                                    </div>
                                  )}
                                </For>
                              </div>
                            </Show>
                          </Card.Body>
                        </Card>
                      )}
                    </Show>

                    <Card variant="outlined">
                      <Card.Body class="flex flex-col gap-2 p-2.5 text-xs">
                        <div class="flex flex-wrap items-center justify-between gap-2">
                          <span class="font-medium text-ink">
                            {props.host.ui.t('view_export')}
                          </span>
                          <div class="flex flex-wrap items-center gap-1.5">
                            <Badge
                              variant={otlpEndpoint() ? 'success' : 'outline'}
                              size="xs"
                            >
                              {otlpEndpoint()
                                ? props.host.ui.t('label_otlp_configured')
                                : props.host.ui.t('label_otlp_unconfigured')}
                            </Badge>
                            <Show when={autoExport() && !hasNetwork()}>
                              <Badge
                                variant="outline"
                                size="xs"
                                class="border-warning/40 bg-warning/10 text-warning-ink"
                              >
                                {props.host.ui.t('error_export_blocked')}
                              </Badge>
                            </Show>
                          </div>
                        </div>

                        <ToggleSwitch
                          size="sm"
                          checked={includeArgs()}
                          onChange={(checked: boolean) => {
                            void handleToggleIncludeArgs(checked);
                          }}
                          label={props.host.ui.t('label_include_args')}
                        />

                        <div class="flex flex-wrap gap-2">
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            data-testid="agent-traces-export-otlp"
                            aria-label={props.host.ui.t('aria_export_otlp')}
                            onClick={handleExportOtlp}
                          >
                            {props.host.ui.t('action_export_otlp')}
                          </Button>
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            data-testid="agent-traces-export-html"
                            aria-label={props.host.ui.t('aria_export_html')}
                            onClick={handleExportHtml}
                          >
                            {props.host.ui.t('action_export_html')}
                          </Button>
                        </div>

                        <Show when={exportedPreview()}>
                          {(preview) => (
                            <div class="flex flex-col gap-1.5 border-t border-edge-divider pt-2">
                              <div class="flex items-center justify-end gap-1.5">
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
                                  onClick={() => setExportedPreview(null)}
                                >
                                  {props.host.ui.t('action_dismiss_preview')}
                                </Button>
                              </div>
                              <pre
                                class="max-h-48 overflow-auto rounded-lg border border-edge-muted bg-panel p-2 text-xs text-ink"
                                data-testid="agent-traces-export-preview"
                                aria-label={props.host.ui.t(
                                  'aria_export_preview'
                                )}
                              >
                                {preview()}
                              </pre>
                            </div>
                          )}
                        </Show>
                      </Card.Body>
                    </Card>

                    <p class="text-xs text-ink-muted">
                      {props.host.ui.t('help_redaction')}
                    </p>
                  </div>
                );
              }}
            </Show>
          </Show>
        </Show>
      </Panel.Body>
    </Panel>
  );
}

export function TracesOverviewPanel(props: ComponentProps): JSX.Element {
  const { Badge, Button, Card, EmptyStatePanel, Panel } = getExtensionUiKit();
  const [tick, setTick] = createSignal(0);
  const [cachedRows, setCachedRows] = createSignal<CachedSessionTotals[]>([]);
  const hasPermission = () => props.host.permissions.has('sessions.read');

  const disposeRefresh = subscribeTraceRefresh(() => setTick((n) => n + 1));
  onCleanup(disposeRefresh);

  createEffect(() => {
    tick();
    if (!hasPermission()) return;
    loadCachedSessionSummaries(props.host)
      .then((rows) => {
        if (!props.host.context.signal.aborted) setCachedRows(rows);
      })
      .catch(() => {});
  });

  const sessions = createMemo<CachedSessionTotals[]>(() => {
    tick();
    const merged = new Map<string, CachedSessionTotals>();
    for (const row of cachedRows()) {
      merged.set(row.sessionId, row);
    }
    for (const row of getTrackedSessionSummaries()) {
      merged.set(row.sessionId, row);
    }
    return [...merged.values()].sort((a, b) =>
      a.sessionId.localeCompare(b.sessionId)
    );
  });

  const aggregate = createMemo(() => {
    const list = sessions();
    return {
      sessions: list.length,
      turns: list.reduce((s, r) => s + r.turns, 0),
      toolCalls: list.reduce((s, r) => s + r.toolCalls, 0),
      errors: list.reduce((s, r) => s + r.errors, 0),
      activeMs: list.reduce((s, r) => s + r.activeMs, 0),
    };
  });

  return (
    <Panel
      class="text-sm text-ink"
      data-testid="agent-traces-overview"
      aria-label={props.host.ui.t('aria_overview_region')}
    >
      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <Show
          when={hasPermission()}
          fallback={
            <Card variant="outlined">
              <Card.Body class="p-2.5 text-xs text-ink-muted">
                {props.host.ui.t('error_no_permission')}
              </Card.Body>
            </Card>
          }
        >
          <Show
            when={sessions().length > 0}
            fallback={
              <EmptyStatePanel
                centered
                title={props.host.ui.t('panel_overview')}
                description={props.host.ui.t('ui_no_sessions')}
              />
            }
          >
            <Card variant="filled">
              <Card.Body class="grid grid-cols-2 gap-2 p-2.5 text-xs">
                <div class="flex flex-col gap-0.5">
                  <span class="text-ink-extra-muted">
                    {props.host.ui.t('label_sessions_tracked')}
                  </span>
                  <span class="font-medium tabular-nums text-ink">
                    {aggregate().sessions}
                  </span>
                </div>
                <div class="flex flex-col gap-0.5">
                  <span class="text-ink-extra-muted">
                    {props.host.ui.t('label_active_time')}
                  </span>
                  <span class="font-medium tabular-nums text-ink">
                    {formatDuration(aggregate().activeMs)}
                  </span>
                </div>
                <div class="flex flex-col gap-0.5">
                  <span class="text-ink-extra-muted">
                    {props.host.ui.t('label_total_calls')}
                  </span>
                  <span class="font-medium tabular-nums text-ink">
                    {aggregate().toolCalls}
                  </span>
                </div>
                <div class="flex flex-col gap-0.5">
                  <span class="text-ink-extra-muted">
                    {props.host.ui.t('label_total_errors')}
                  </span>
                  <span class="font-medium tabular-nums text-ink">
                    {aggregate().errors}
                  </span>
                </div>
              </Card.Body>
            </Card>

            <ul class="flex flex-col gap-2">
              <For each={sessions()}>
                {(row) => (
                  <li>
                    <Card variant="outlined">
                      <Card.Body class="flex items-center justify-between gap-2 p-2.5 text-xs">
                        <div class="min-w-0">
                          <div class="truncate font-medium text-ink">
                            {row.sessionId}
                          </div>
                          <div class="flex flex-wrap gap-1.5 text-ink-muted tabular-nums">
                            <span>
                              {props.host.ui.t('label_total_turns')}:{' '}
                              {row.turns}
                            </span>
                            <span>
                              {props.host.ui.t('label_total_calls')}:{' '}
                              {row.toolCalls}
                            </span>
                            <span>{formatDuration(row.activeMs)}</span>
                            <Show when={row.errors > 0}>
                              <Badge
                                variant="outline"
                                size="xs"
                                class="border-failure/40 bg-failure/10 text-failure-ink"
                              >
                                {row.errors}{' '}
                                {props.host.ui.t('label_total_errors')}
                              </Badge>
                            </Show>
                          </div>
                        </div>
                        <Button
                          type="button"
                          variant="outline"
                          size="xs"
                          onClick={() => {
                            void props.host.ui.open('trace', {
                              type: 'agent-session',
                              id: row.sessionId,
                              title: row.sessionId,
                            });
                          }}
                        >
                          {props.host.ui.t('action_open_trace')}
                        </Button>
                      </Card.Body>
                    </Card>
                  </li>
                )}
              </For>
            </ul>
          </Show>
          <p class="text-xs text-ink-muted">
            {props.host.ui.t('help_redaction')}
          </p>
        </Show>
      </Panel.Body>
    </Panel>
  );
}

export function SettingsPage(props: ComponentProps): JSX.Element {
  const { Button, Card, Input, ToggleSwitch } = getExtensionUiKit();
  const [endpoint, setEndpoint] = createSignal(
    props.host.settings.get<string>('otlp-endpoint') ?? ''
  );
  const [patterns, setPatterns] = createSignal(
    props.host.settings.get<string>('redaction-patterns') ?? ''
  );
  const [autoExport, setAutoExport] = createSignal(
    Boolean(props.host.settings.get<boolean>('auto-export'))
  );
  const [includeArgs, setIncludeArgs] = createSignal(
    Boolean(props.host.settings.get<boolean>('export-includes-arguments'))
  );
  const [endpointError, setEndpointError] = createSignal<string | null>(null);
  const hasNetwork = () => props.host.permissions.has('network.connect');
  const invalidPatterns = createMemo(() => findInvalidPatterns(patterns()));

  const saveEndpoint = async () => {
    const trimmed = endpoint().trim();
    if (!validateEndpointUrl(trimmed)) {
      setEndpointError(props.host.ui.t('error_invalid_endpoint'));
      return;
    }
    setEndpointError(null);
    await props.host.settings.set('otlp-endpoint', trimmed);
    props.host.ui.toast('toast_settings_saved');
  };

  const savePatterns = async () => {
    if (invalidPatterns().length > 0) return;
    await props.host.settings.set('redaction-patterns', patterns());
    props.host.ui.toast('toast_settings_saved');
  };

  return (
    <section
      class="flex flex-col gap-3 p-3 text-sm text-ink"
      data-testid="agent-traces-settings"
      aria-label={props.host.ui.t('aria_settings_region')}
    >
      <p class="text-xs text-ink-muted">{props.host.ui.t('help_redaction')}</p>

      <Card variant="outlined">
        <Card.Body class="flex flex-col gap-2.5 p-3 text-xs">
          <div class="flex flex-col gap-1">
            <span class="font-medium text-ink">
              {props.host.ui.t('setting_otlp-endpoint_label')}
            </span>
            <span class="text-ink-muted">
              {props.host.ui.t('setting_otlp-endpoint_help')}
            </span>
            <div class="flex items-center gap-2">
              <Input
                type="url"
                size="sm"
                aria-label={props.host.ui.t('label_otlp_endpoint')}
                placeholder="https://collector.opentelemetry.local/v1/traces"
                value={endpoint()}
                onInput={(e: InputEvent) =>
                  setEndpoint((e.currentTarget as HTMLInputElement).value)
                }
              />
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => {
                  void saveEndpoint();
                }}
              >
                {props.host.ui.t('action_save_endpoint')}
              </Button>
            </div>
            <Show when={endpointError()}>
              {(msg) => (
                <p class="text-xs text-failure-ink" role="alert">
                  {msg()}
                </p>
              )}
            </Show>
          </div>

          <ToggleSwitch
            size="md"
            checked={autoExport()}
            onChange={(checked: boolean) => {
              setAutoExport(checked);
              // A refused save puts the switch back.
              props.host.settings
                .set('auto-export', checked)
                .catch(() => setAutoExport(!checked));
            }}
            label={props.host.ui.t('setting_auto-export_label')}
          />

          <ToggleSwitch
            size="md"
            checked={includeArgs()}
            onChange={(checked: boolean) => {
              setIncludeArgs(checked);
              props.host.settings
                .set('export-includes-arguments', checked)
                .catch(() => setIncludeArgs(!checked));
            }}
            label={props.host.ui.t('setting_export-includes-arguments_label')}
          />
        </Card.Body>
      </Card>

      <Card variant="outlined">
        <Card.Body class="flex flex-col gap-2 p-3 text-xs">
          <span class="font-medium text-ink">
            {props.host.ui.t('setting_redaction-patterns_label')}
          </span>
          <span class="text-ink-muted">
            {props.host.ui.t('setting_redaction-patterns_help')}
          </span>
          <div class="flex items-center gap-2">
            <Input
              type="text"
              size="sm"
              aria-label={props.host.ui.t('setting_redaction-patterns_label')}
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
        </Card.Body>
      </Card>

      <Show when={autoExport() && !hasNetwork()}>
        <Card variant="outlined" class="border-warning/40 bg-warning/10">
          <Card.Body class="p-2.5">
            <p class="text-xs text-warning-ink" role="alert">
              {props.host.ui.t('error_export_blocked')}
            </p>
          </Card.Body>
        </Card>
      </Show>
    </section>
  );
}
