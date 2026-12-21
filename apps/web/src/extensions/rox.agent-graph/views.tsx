// SolidJS views for `rox.agent-graph`: side panel, overview rail panel and settings page.
// Every user-visible string (including aria-labels and errors) comes from `host.ui.t(...)`.

import type { ComponentProps, Host } from '@rox-one/extension-sdk';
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
  FOLD_SUFFIX,
  filterActive,
  type GraphNode,
  layoutGraph,
  NODE_HEIGHT,
  NODE_WIDTH,
  type NodeKind,
  type NodeStatus,
  UNFOLD_SUFFIX,
} from './core/layout';
import type { GraphSnapshot } from './core/reducer';
import {
  DEFAULT_VIEW_PREFS,
  getGraphHub,
  hydrateGraphFromHost,
  loadViewPreferences,
  openNodeSource,
  saveViewPreferences,
  type ViewPreferences,
} from './core/store';

const KIND_CLASS: Readonly<Record<NodeKind, string>> = {
  task: 'border-cyan/60 bg-cyan-bg',
  session: 'border-blue/60 bg-blue-bg',
  turn: 'border-edge bg-surface-2',
  tool: 'border-amber/50 bg-amber-bg',
  subagent: 'border-violet/60 bg-violet-bg',
  more: 'border-dashed border-edge bg-transparent',
};

const STATUS_CLASS: Readonly<Record<NodeStatus, string>> = {
  running: 'border-accent bg-accent-bg',
  waiting: 'border-warning bg-warning-bg',
  queued: 'border-edge bg-surface-2',
  done: 'border-success bg-success-bg',
  failed: 'border-failure bg-failure-bg',
  cancelled: 'border-edge-muted bg-surface-2',
  idle: 'border-edge bg-surface-1',
};

function statusKey(status: NodeStatus): string {
  return `status_${status}`;
}

function kindKey(kind: NodeKind): string {
  return `kind_${kind}`;
}

function GraphCanvas(props: {
  host: Host;
  scopeSessionId?: string;
}): JSX.Element {
  const [hasPermission, setHasPermission] = createSignal(
    props.host.permissions.has('sessions.read')
  );
  const [snapshot, setSnapshot] = createSignal<GraphSnapshot>(
    getGraphHub()?.snapshot() ?? { nodes: [], edges: [], truncated: false }
  );
  const [prefs, setPrefs] = createSignal<ViewPreferences>(DEFAULT_VIEW_PREFS);
  const [selected, setSelected] = createSignal<GraphNode | undefined>(
    undefined
  );
  const [navError, setNavError] = createSignal<string | undefined>(undefined);
  const [zoom, setZoom] = createSignal(1);
  const [overrides, setOverrides] = createSignal<Map<string, boolean>>(
    new Map()
  );

  createEffect(() => {
    const load = async () => {
      const loaded = await loadViewPreferences(props.host);
      if (props.host.context.signal.aborted) return;
      setPrefs(loaded);
      const map = new Map<string, boolean>();
      for (const id of loaded.collapsedIds) map.set(id, true);
      setOverrides(map);
    };
    load().catch(() => {});
  });

  const disposePerm = props.host.permissions.onChange(() => {
    setHasPermission(props.host.permissions.has('sessions.read'));
  });
  const hub = getGraphHub();
  const disposeHub = hub?.subscribe((next) => setSnapshot(next));
  createEffect(() => {
    const id = props.scopeSessionId;
    if (!hasPermission()) return;
    hydrateGraphFromHost(props.host, id).catch(() => {});
  });
  onCleanup(() => {
    disposePerm();
    disposeHub?.();
  });

  const visibleNodes = createMemo(() => {
    const base = snapshot().nodes;
    const scoped = props.scopeSessionId
      ? base.filter(
          (n) =>
            n.sessionId === props.scopeSessionId ||
            n.id === props.scopeSessionId
        )
      : base;
    return prefs().activeOnly ? filterActive(scoped) : scoped;
  });

  const layout = createMemo(() =>
    layoutGraph(visibleNodes(), overrides(), {
      earlierSteps: (count) => props.host.ui.t('ui_earlier_steps', { count }),
      clickToShow: () => props.host.ui.t('ui_click_to_show'),
    })
  );

  const toggleActiveOnly = async () => {
    const next: ViewPreferences = {
      ...prefs(),
      activeOnly: !prefs().activeOnly,
    };
    setPrefs(next);
    await saveViewPreferences(props.host, next);
  };

  const toggleColorBy = async () => {
    const next: ViewPreferences = {
      ...prefs(),
      colorBy: prefs().colorBy === 'type' ? 'status' : 'type',
    };
    setPrefs(next);
    await saveViewPreferences(props.host, next);
  };

  const handleNodeClick = async (node: GraphNode) => {
    setNavError(undefined);
    if (
      node.kind === 'more' &&
      node.id.endsWith(FOLD_SUFFIX) &&
      node.parentId
    ) {
      const next = new Map(overrides());
      next.set(node.parentId + UNFOLD_SUFFIX, true);
      setOverrides(next);
      return;
    }
    setSelected(node);
  };

  const handleOpenSource = async (node: GraphNode) => {
    setNavError(undefined);
    try {
      await openNodeSource(props.host, node);
    } catch {
      setNavError(props.host.ui.t('error_load_failed'));
    }
  };

  return (
    <section
      class="flex flex-col gap-3 p-3 text-sm"
      data-testid="agent-graph-panel"
      aria-label={props.host.ui.t('aria_graph_region')}
    >
      <Show
        when={hasPermission()}
        fallback={
          <p
            class="text-sm text-ink-muted"
            role="alert"
            data-testid="agent-graph-no-permission"
          >
            {props.host.ui.t('error_no_permission')}
          </p>
        }
      >
        <header class="flex flex-wrap items-center gap-2">
          <button
            type="button"
            class="rounded border px-2 py-1 text-xs"
            aria-label={props.host.ui.t('aria_toggle_active')}
            onClick={async () => {
              await toggleActiveOnly();
            }}
          >
            {prefs().activeOnly
              ? props.host.ui.t('ui_filter_active')
              : props.host.ui.t('ui_filter_all')}
          </button>
          <button
            type="button"
            class="rounded border px-2 py-1 text-xs"
            aria-label={props.host.ui.t('aria_toggle_color')}
            onClick={async () => {
              await toggleColorBy();
            }}
          >
            {prefs().colorBy === 'type'
              ? props.host.ui.t('setting_color-by_type')
              : props.host.ui.t('setting_color-by_status')}
          </button>
          <button
            type="button"
            class="rounded border px-2 py-1 text-xs"
            aria-label={props.host.ui.t('aria_zoom_in')}
            onClick={() =>
              setZoom((z) => Math.min(2, Number((z + 0.25).toFixed(2))))
            }
          >
            {props.host.ui.t('ui_zoom_in')}
          </button>
          <button
            type="button"
            class="rounded border px-2 py-1 text-xs"
            aria-label={props.host.ui.t('aria_zoom_out')}
            onClick={() =>
              setZoom((z) => Math.max(0.5, Number((z - 0.25).toFixed(2))))
            }
          >
            {props.host.ui.t('ui_zoom_out')}
          </button>
          <span class="ml-auto text-xs text-ink-muted">
            {props.host.ui.t('ui_node_count', { count: visibleNodes().length })}
          </span>
        </header>

        <Show when={snapshot().truncated}>
          <p class="text-xs text-warning-ink" role="status">
            {props.host.ui.t('state_truncated', {
              count: snapshot().nodes.length,
            })}
          </p>
        </Show>

        <Show
          when={layout().nodes.length > 0}
          fallback={
            <p class="text-xs text-ink-muted">{props.host.ui.t('ui_empty')}</p>
          }
        >
          <div
            class="relative overflow-auto rounded border p-2"
            data-testid="agent-graph-canvas"
          >
            <svg
              role="img"
              aria-label={props.host.ui.t('aria_graph_canvas')}
              width={Math.round(layout().width * zoom())}
              height={Math.round(layout().height * zoom())}
              viewBox={`0 0 ${layout().width} ${layout().height}`}
            >
              <For each={layout().edges}>
                {(edge) => {
                  const x1 = edge.from.x + NODE_WIDTH;
                  const y1 = edge.from.y + NODE_HEIGHT / 2;
                  const x2 = edge.to.x;
                  const y2 = edge.to.y + NODE_HEIGHT / 2;
                  const mid = (x1 + x2) / 2;
                  return (
                    <path
                      d={`M ${x1} ${y1} C ${mid} ${y1}, ${mid} ${y2}, ${x2} ${y2}`}
                      fill="none"
                      stroke="currentColor"
                      stroke-opacity="0.35"
                      stroke-width="1.5"
                    />
                  );
                }}
              </For>
            </svg>

            <ul
              class="mt-2 flex flex-col gap-1"
              data-testid="agent-graph-nodes"
            >
              <For each={layout().nodes}>
                {(item) => {
                  const colorClass = () =>
                    prefs().colorBy === 'status'
                      ? STATUS_CLASS[item.node.status]
                      : KIND_CLASS[item.node.kind];
                  return (
                    <li
                      class={`flex items-center justify-between rounded border px-2 py-1 ${colorClass()}`}
                      data-node-id={item.node.id}
                    >
                      <button
                        type="button"
                        class="flex flex-1 flex-col text-left"
                        aria-label={props.host.ui.t('aria_select_node', {
                          label: item.node.label,
                        })}
                        onClick={async () => {
                          await handleNodeClick(item.node);
                        }}
                      >
                        {/* Labels come from agent/session text: rendered strictly as text. */}
                        <span class="font-medium">{item.node.label}</span>
                        <span class="text-xs text-ink-muted">
                          {props.host.ui.t(kindKey(item.node.kind))}
                          {' · '}
                          {props.host.ui.t(statusKey(item.node.status))}
                        </span>
                      </button>
                    </li>
                  );
                }}
              </For>
            </ul>
          </div>
        </Show>

        <Show when={selected()}>
          {(node) => (
            <aside
              class="flex flex-col gap-2 rounded border p-2"
              data-testid="agent-graph-details"
              aria-label={props.host.ui.t('aria_node_details')}
            >
              <div class="font-medium">{node().label}</div>
              <div class="text-xs text-ink-muted">
                {props.host.ui.t(kindKey(node().kind))}
                {' · '}
                {props.host.ui.t(statusKey(node().status))}
              </div>
              <button
                type="button"
                class="self-start rounded border px-2 py-1 text-xs"
                data-testid="agent-graph-open-source"
                aria-label={props.host.ui.t('aria_open_source')}
                onClick={async () => {
                  await handleOpenSource(node());
                }}
              >
                {props.host.ui.t('action_open_source')}
              </button>
              <Show when={navError()}>
                {(err) => (
                  <p class="text-xs text-failure-ink" role="alert">
                    {err()}
                  </p>
                )}
              </Show>
            </aside>
          )}
        </Show>
      </Show>
    </section>
  );
}

export function AgentGraphPanel(props: ComponentProps): JSX.Element {
  const sessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : undefined;
  return <GraphCanvas host={props.host} scopeSessionId={sessionId()} />;
}

export function AgentGraphOverviewPanel(props: ComponentProps): JSX.Element {
  return <GraphCanvas host={props.host} />;
}

export function SettingsPage(props: ComponentProps): JSX.Element {
  const windowHours = () =>
    props.host.settings.get<number>('window-hours') ?? 12;
  const maxSessions = () =>
    props.host.settings.get<number>('max-sessions') ?? 20;
  const turnsPerSession = () =>
    props.host.settings.get<number>('turns-per-session') ?? 3;
  const colorBy = () => props.host.settings.get<string>('color-by') ?? 'type';

  return (
    <section
      class="flex flex-col gap-2 p-3 text-sm"
      data-testid="agent-graph-settings"
      aria-label={props.host.ui.t('aria_settings_region')}
    >
      <p class="text-xs text-ink-muted">{props.host.ui.t('help_collapsed')}</p>
      <dl class="grid grid-cols-2 gap-1 text-xs">
        <dt>{props.host.ui.t('setting_window-hours_label')}</dt>
        <dd>{windowHours()}</dd>
        <dt>{props.host.ui.t('setting_max-sessions_label')}</dt>
        <dd>{maxSessions()}</dd>
        <dt>{props.host.ui.t('setting_turns-per-session_label')}</dt>
        <dd>{turnsPerSession()}</dd>
        <dt>{props.host.ui.t('setting_color-by_label')}</dt>
        <dd>
          {colorBy() === 'status'
            ? props.host.ui.t('setting_color-by_status')
            : props.host.ui.t('setting_color-by_type')}
        </dd>
      </dl>
    </section>
  );
}
