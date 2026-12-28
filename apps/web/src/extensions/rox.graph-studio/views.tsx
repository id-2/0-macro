// SolidJS views for `rox.graph-studio`.

import type { ComponentProps } from '@rox-one/extension-sdk';
import { getExtensionUiKit, useHostTranslate } from '@rox-one/extension-sdk/ui';
import {
  createMemo,
  createResource,
  createSignal,
  For,
  type JSX,
  Show,
} from 'solid-js';
import {
  computeGraphLayout,
  DEFAULT_GRAPH,
  loadGraph,
  loadRuns,
  NODE_KINDS,
  recordSimulatedRun,
  removeDanglingEdges,
  saveGraph,
  separateDuplicates,
  validateWorkflowGraph,
  type WorkflowGraph,
  type WorkflowNodeKind,
  type WorkflowRunStatus,
} from './model';

interface SelectOption {
  readonly value: string;
  readonly label: string;
}

function runStatusVariant(
  status: WorkflowRunStatus
): 'success' | 'accent' | 'secondary' | 'outline' {
  switch (status) {
    case 'done':
      return 'success';
    case 'running':
      return 'accent';
    case 'waiting':
    case 'failed':
      return 'outline';
    default:
      return 'secondary';
  }
}

export function StudioPanel(props: ComponentProps): JSX.Element {
  const {
    Badge,
    Button,
    Card,
    CountBadge,
    EmptyStatePanel,
    Input,
    Panel,
    Select,
    Tabs,
    toast,
  } = getExtensionUiKit();
  const t = useHostTranslate(props.host);

  const [tab, setTab] = createSignal<'builder' | 'runs'>('builder');
  const [graphState, setGraphState] =
    createSignal<WorkflowGraph>(DEFAULT_GRAPH);
  const [nodeTitle, setNodeTitle] = createSignal('');
  const [nodeKind, setNodeKind] = createSignal<WorkflowNodeKind>('step');
  const [edgeFrom, setEdgeFrom] = createSignal(
    DEFAULT_GRAPH.nodes[0]?.id ?? ''
  );
  const [edgeTo, setEdgeTo] = createSignal(DEFAULT_GRAPH.nodes[1]?.id ?? '');

  let mutated = false;
  createResource(async () => {
    const loaded = await loadGraph(props.host);
    if (!mutated) {
      setGraphState(loaded);
      setEdgeFrom(loaded.nodes[0]?.id ?? '');
      setEdgeTo(loaded.nodes[1]?.id ?? loaded.nodes[0]?.id ?? '');
    }
    return loaded;
  });

  const [runs, { refetch: refetchRuns }] = createResource(() =>
    loadRuns(props.host)
  );

  const validation = createMemo(() => validateWorkflowGraph(graphState()));
  const layout = createMemo(() => computeGraphLayout(graphState()));
  const [confirmRemoval, setConfirmRemoval] = createSignal(false);
  const missingEntry = () =>
    validation().issues.some(({ code }) => code === 'missing_entry');
  const hasBrokenLinks = () =>
    validation().issues.some(
      ({ code }) => code === 'missing_source' || code === 'missing_target'
    );

  const kindOptions = createMemo<SelectOption[]>(() =>
    NODE_KINDS.map((kind) => ({
      value: kind,
      label: t(`node_${kind}`),
    }))
  );

  const nodeOptions = createMemo<SelectOption[]>(() =>
    graphState().nodes.map((node) => ({
      value: node.id,
      label: node.label,
    }))
  );

  const persistGraph = async (next: WorkflowGraph) => {
    mutated = true;
    setConfirmRemoval(false);
    setGraphState(next);
    await saveGraph(props.host, next);
  };

  const handleAddNode = async () => {
    const label = nodeTitle().trim();
    if (!label) return;
    const id = `n-${Date.now()}-${graphState().nodes.length + 1}`;
    const current = graphState();
    const next: WorkflowGraph = {
      ...current,
      entryNodeId: current.nodes.length ? current.entryNodeId : id,
      nodes: [...current.nodes, { id, label, kind: nodeKind() }],
    };
    setNodeTitle('');
    await persistGraph(next);
    if (!edgeFrom()) setEdgeFrom(id);
    if (!edgeTo()) setEdgeTo(id);
  };

  const handleAddEdge = async () => {
    const from = edgeFrom();
    const to = edgeTo();
    const current = graphState();
    const exists = (id: string) => current.nodes.some((node) => node.id === id);
    if (!from || !to || from === to || !exists(from) || !exists(to)) {
      toast.alert(t('error_invalid_edge'));
      return;
    }
    if (current.edges.some((edge) => edge.from === from && edge.to === to)) {
      toast.alert(t('validation_duplicate_edge', { nodes: `${from} → ${to}` }));
      return;
    }
    await persistGraph({
      ...current,
      edges: [...current.edges, { from, to }],
    });
  };

  const handleRemoveNode = async (nodeId: string) => {
    const current = graphState();
    const nodes = current.nodes.filter((node) => node.id !== nodeId);
    const edges = current.edges.filter(
      (edge) => edge.from !== nodeId && edge.to !== nodeId
    );
    const entryNodeId =
      current.entryNodeId === nodeId
        ? (nodes[0]?.id ?? '')
        : current.entryNodeId;
    if (edgeFrom() === nodeId) setEdgeFrom('');
    if (edgeTo() === nodeId) setEdgeTo('');
    await persistGraph({ ...current, entryNodeId, nodes, edges });
  };

  const handleRun = async () => {
    if (!props.host.permissions.has('sessions.read')) {
      toast.failure(t('error_no_permission'));
      return;
    }
    if (!validation().valid) {
      toast.alert(t('toast_invalid_graph'));
      return;
    }
    await recordSimulatedRun(props.host, graphState());
    await refetchRuns();
    toast.success(t('toast_run_started'));
    setTab('runs');
  };

  return (
    <Panel
      class="h-full min-h-0 text-sm text-ink"
      data-testid="graph-studio-panel"
      aria-label={t('aria_studio_panel')}
    >
      <Panel.Header class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <span class="font-semibold text-ink">{graphState().name}</span>
          <CountBadge count={graphState().nodes.length} variant="neutral" />
          <Badge
            size="xs"
            variant={validation().valid ? 'success' : 'outline'}
            class={
              validation().valid
                ? undefined
                : 'border-failure/35 bg-failure-bg text-failure-ink'
            }
            data-testid="graph-validation-badge"
          >
            {validation().valid ? t('status_valid') : t('status_invalid')}
          </Badge>
        </div>
        <Button
          size="xs"
          variant="primary"
          disabled={!validation().valid}
          data-testid="graph-run-button"
          onClick={() => {
            void handleRun();
          }}
        >
          {t('action_run')}
        </Button>
      </Panel.Header>

      <Panel.Toolbar class="flex flex-wrap items-center justify-between gap-2">
        <Tabs
          size="sm"
          value={tab()}
          aria-label={t('aria_studio_panel')}
          onChange={(next: 'builder' | 'runs') => setTab(next)}
          options={[
            { value: 'builder', label: t('tab_builder') },
            {
              value: 'runs',
              label: t('tab_runs'),
              count: (runs() ?? []).length,
            },
          ]}
        />
        <div class="flex items-center gap-2 text-xs text-ink-muted">
          <span>{t('metric_nodes', { count: graphState().nodes.length })}</span>
          <span>{t('metric_edges', { count: graphState().edges.length })}</span>
        </div>
      </Panel.Toolbar>

      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <Show
          when={tab() === 'builder'}
          fallback={
            <div
              class="flex flex-col gap-2"
              role="region"
              data-testid="graph-runs-timeline"
              aria-label={t('aria_timeline')}
            >
              <Show
                when={(runs() ?? []).length > 0}
                fallback={
                  <EmptyStatePanel centered description={t('timeline_empty')} />
                }
              >
                <For each={runs() ?? []}>
                  {(run) => (
                    <Card variant="outlined">
                      <Card.Header class="flex flex-row items-center justify-between gap-2 pb-2">
                        <span class="font-medium text-ink">
                          {run.graphName} ({run.runId})
                        </span>
                        <Badge size="xs" variant={runStatusVariant(run.status)}>
                          {t(`status_${run.status}`)}
                        </Badge>
                      </Card.Header>
                      <Card.Body class="flex flex-col gap-1.5 pt-0">
                        <For each={run.timeline}>
                          {(entry) => (
                            <div class="flex items-center justify-between gap-2 rounded border border-edge-muted bg-control px-2 py-1 text-xs">
                              <div class="flex items-center gap-2">
                                <Badge size="xs" variant="secondary">
                                  {t(`node_${entry.kind}`)}
                                </Badge>
                                <span class="text-ink">{entry.label}</span>
                              </div>
                              <div class="flex items-center gap-2">
                                <span class="text-ink-muted tabular-nums">
                                  {entry.durationMs}ms
                                </span>
                                <Badge
                                  size="xs"
                                  variant={runStatusVariant(entry.status)}
                                >
                                  {t(`status_${entry.status}`)}
                                </Badge>
                              </div>
                            </div>
                          )}
                        </For>
                      </Card.Body>
                    </Card>
                  )}
                </For>
              </Show>
            </div>
          }
        >
          <Show
            when={validation().valid}
            fallback={
              <Card
                variant="outlined"
                class="border-failure/35 bg-failure-bg"
                data-testid="graph-validation-errors"
              >
                <Card.Body class="flex flex-col gap-1 p-2.5 text-xs text-failure-ink">
                  <For each={validation().issues}>
                    {(issue) => (
                      <span>
                        {t(`validation_${issue.code}`, {
                          nodes: issue.nodeIds
                            .map((id) => id || '?')
                            .join(
                              issue.code === 'cycle' ||
                                issue.code === 'unreachable'
                                ? ', '
                                : ' → '
                            ),
                        })}
                      </span>
                    )}
                  </For>
                  <Show
                    when={validation().issues.some(
                      ({ code }) =>
                        code === 'duplicate_edge' ||
                        code === 'duplicate_node' ||
                        code === 'invalid_node_id'
                    )}
                  >
                    <p>{t('repair_explanation')}</p>
                    <Button
                      size="sm"
                      variant="secondary"
                      onClick={() => {
                        void persistGraph(separateDuplicates(graphState()));
                      }}
                    >
                      {t('repair_duplicates')}
                    </Button>
                  </Show>
                  <Show when={hasBrokenLinks()}>
                    <Button
                      size="sm"
                      variant="secondary"
                      onClick={() => {
                        if (!confirmRemoval()) {
                          setConfirmRemoval(true);
                          return;
                        }
                        void persistGraph(removeDanglingEdges(graphState()));
                      }}
                    >
                      {confirmRemoval()
                        ? t('confirm_remove_broken')
                        : t('remove_broken')}
                    </Button>
                    <Show when={confirmRemoval()}>
                      <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => setConfirmRemoval(false)}
                      >
                        {t('cancel_repair')}
                      </Button>
                    </Show>
                  </Show>
                </Card.Body>
              </Card>
            }
          >
            <Card variant="outlined" class="border-success/35 bg-success-bg">
              <Card.Body class="p-2 text-xs text-success-ink">
                {t('validation_ok')}
              </Card.Body>
            </Card>
          </Show>

          <Card variant="outlined">
            <Card.Body class="overflow-x-auto p-2">
              <svg
                width={layout().width}
                height={layout().height}
                viewBox={`0 0 ${layout().width} ${layout().height}`}
                role="img"
                aria-label={t('aria_graph_svg')}
                data-testid="graph-svg-canvas"
              >
                <For each={layout().edges}>
                  {(edge) => (
                    <path
                      d={`M ${edge.fromX} ${edge.fromY} C ${edge.fromX + 24} ${edge.fromY}, ${edge.toX - 24} ${edge.toY}, ${edge.toX} ${edge.toY}`}
                      fill="none"
                      stroke="currentColor"
                      stroke-width="1.5"
                      class="text-ink-muted"
                    />
                  )}
                </For>
                <For each={layout().nodes}>
                  {(item) => (
                    <g transform={`translate(${item.x}, ${item.y})`}>
                      <rect
                        width="148"
                        height="52"
                        rx="8"
                        class="fill-surface stroke-edge-muted"
                        stroke-width="1.2"
                      />
                      <text
                        x="10"
                        y="20"
                        class="fill-ink-muted text-[10px] font-medium"
                      >
                        {t(`node_${item.node.kind}`)}
                      </text>
                      <text
                        x="10"
                        y="38"
                        class="fill-ink text-[12px] font-semibold"
                      >
                        {item.node.label.slice(0, 18)}
                      </text>
                    </g>
                  )}
                </For>
              </svg>
            </Card.Body>
          </Card>

          <Card variant="outlined">
            <Card.Body class="flex flex-col gap-2 p-3">
              <div class="flex flex-wrap items-center gap-2">
                <div class="min-w-36 flex-1">
                  <Input
                    size="sm"
                    value={nodeTitle()}
                    placeholder={t('placeholder_node_title')}
                    aria-label={t('label_node_title')}
                    onInput={(
                      event: InputEvent & { currentTarget: HTMLInputElement }
                    ) => setNodeTitle(event.currentTarget.value)}
                  />
                </div>
                <div class="w-32">
                  <Select
                    options={kindOptions()}
                    optionValue="value"
                    optionTextValue="label"
                    aria-label={t('label_node_kind')}
                    value={
                      kindOptions().find((opt) => opt.value === nodeKind()) ??
                      null
                    }
                    onChange={(opt: SelectOption | null) => {
                      if (opt) setNodeKind(opt.value as WorkflowNodeKind);
                    }}
                  />
                </div>
                <Button
                  size="sm"
                  variant="secondary"
                  data-testid="graph-add-node"
                  onClick={() => {
                    void handleAddNode();
                  }}
                >
                  {t('action_add_node')}
                </Button>
              </div>

              <div class="flex flex-wrap items-center gap-2">
                <div class="min-w-32 flex-1">
                  <Select
                    options={nodeOptions()}
                    optionValue="value"
                    optionTextValue="label"
                    aria-label={t('label_edge_from')}
                    value={
                      nodeOptions().find((opt) => opt.value === edgeFrom()) ??
                      null
                    }
                    onChange={(opt: SelectOption | null) => {
                      if (opt) setEdgeFrom(opt.value);
                    }}
                  />
                </div>
                <div class="min-w-32 flex-1">
                  <Select
                    options={nodeOptions()}
                    optionValue="value"
                    optionTextValue="label"
                    aria-label={t('label_edge_to')}
                    value={
                      nodeOptions().find((opt) => opt.value === edgeTo()) ??
                      null
                    }
                    onChange={(opt: SelectOption | null) => {
                      if (opt) setEdgeTo(opt.value);
                    }}
                  />
                </div>
                <Button
                  size="sm"
                  variant="secondary"
                  data-testid="graph-add-edge"
                  onClick={() => {
                    void handleAddEdge();
                  }}
                >
                  {t('action_add_edge')}
                </Button>
              </div>
            </Card.Body>
          </Card>

          <div class="flex flex-col gap-1.5">
            <For each={graphState().nodes}>
              {(node) => (
                <div class="flex items-center justify-between gap-2 rounded border border-edge-muted bg-control px-2.5 py-1.5 text-xs">
                  <div class="flex items-center gap-2">
                    <Badge size="xs" variant="outline">
                      {t(`node_${node.kind}`)}
                    </Badge>
                    <span class="font-medium text-ink">{node.label}</span>
                    <Show
                      when={
                        missingEntry() &&
                        typeof node.id === 'string' &&
                        node.id.trim() &&
                        graphState().nodes.filter((n) => n.id === node.id)
                          .length === 1
                      }
                    >
                      <Button
                        size="xs"
                        variant="secondary"
                        onClick={() => {
                          void persistGraph({
                            ...graphState(),
                            entryNodeId: node.id,
                          });
                        }}
                      >
                        {t('make_entry')}
                      </Button>
                    </Show>
                  </div>
                  <Button
                    size="xs"
                    variant="ghost"
                    disabled={
                      graphState().nodes.filter((item) => item.id === node.id)
                        .length > 1
                    }
                    onClick={() => {
                      void handleRemoveNode(node.id);
                    }}
                  >
                    {t('action_remove_node')}
                  </Button>
                </div>
              )}
            </For>
          </div>
        </Show>
      </Panel.Body>
    </Panel>
  );
}
