// SolidJS views for `rox.agent-graph`: interactive SVG session/area graph
// with zoom, pan, fit-to-view, SplitPanel node focus inspector, editable
// project areas persisted in host.storage, and settings page.
// Zero raw HTML controls; every user-visible string comes from `host.ui.t(...)`.

import type { ComponentProps, Host } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  ConfirmDialog,
  CountBadge,
  EmptyStatePanel,
  Input,
  Panel,
  Select,
  SplitPanel,
  Tabs,
  TextField,
  toast,
  useHostSetting,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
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
  computeFitTransform,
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
  loadProjectAreas,
  loadViewPreferences,
  openNodeSource,
  type ProjectArea,
  saveProjectAreas,
  saveViewPreferences,
  type ViewPreferences,
} from './core/store';

type ViewMode = 'canvas' | 'list' | 'areas';

function statusKey(status: NodeStatus): string {
  return `status_${status}`;
}

function kindKey(kind: NodeKind): string {
  return `kind_${kind}`;
}

function statusBadgeVariant(
  status: NodeStatus
): 'accent' | 'success' | 'outline' | 'secondary' {
  if (status === 'running') return 'accent';
  if (status === 'done') return 'success';
  if (status === 'failed' || status === 'cancelled') return 'outline';
  return 'secondary';
}

function kindBadgeVariant(
  kind: NodeKind
): 'accent' | 'success' | 'outline' | 'secondary' {
  if (kind === 'session') return 'accent';
  if (kind === 'task') return 'success';
  if (kind === 'subagent') return 'secondary';
  return 'outline';
}

function svgStrokeForNode(
  node: GraphNode,
  colorBy: 'type' | 'status',
  isSelected: boolean
): string {
  if (isSelected) return 'var(--color-accent)';
  if (colorBy === 'status') {
    if (node.status === 'running') return 'var(--color-accent)';
    if (node.status === 'done') return 'var(--color-success)';
    if (node.status === 'waiting') return 'var(--color-warning)';
    if (node.status === 'failed') return 'var(--color-failure)';
    return 'var(--color-edge)';
  }
  if (node.kind === 'task') return 'var(--color-success)';
  if (node.kind === 'session') return 'var(--color-accent)';
  if (node.kind === 'subagent') return 'var(--color-warning)';
  return 'var(--color-edge)';
}

function svgFillForNode(node: GraphNode, isSelected: boolean): string {
  if (isSelected) return 'var(--color-surface-2)';
  if (node.kind === 'more') return 'transparent';
  return 'var(--color-surface-1)';
}

function GraphCanvas(props: {
  host: Host;
  scopeSessionId?: string;
}): JSX.Element {
  const t = useHostTranslate(props.host);
  const [hasPermission, setHasPermission] = createSignal(
    props.host.permissions.has('sessions.read')
  );
  const [snapshot, setSnapshot] = createSignal<GraphSnapshot>(
    getGraphHub()?.snapshot() ?? { nodes: [], edges: [], truncated: false }
  );
  const [prefs, setPrefs] = createSignal<ViewPreferences>(DEFAULT_VIEW_PREFS);
  const [areas, setAreas] = createSignal<ProjectArea[]>([]);
  const [areaFilterId, setAreaFilterId] = createSignal<string>('all');
  const [viewMode, setViewMode] = createSignal<ViewMode>('canvas');
  const [selectedId, setSelectedId] = createSignal<string | undefined>(
    undefined
  );
  const [navError, setNavError] = createSignal<string | undefined>(undefined);
  const [zoom, setZoom] = createSignal(1);
  const [pan, setPan] = createSignal({ x: 16, y: 16 });
  const [overrides, setOverrides] = createSignal<Map<string, boolean>>(
    new Map()
  );

  // Project area editor state
  const [editingAreaId, setEditingAreaId] = createSignal<string | 'new' | null>(
    null
  );
  const [areaName, setAreaName] = createSignal('');
  const [areaDesc, setAreaDesc] = createSignal('');
  const [areaFormError, setAreaFormError] = createSignal<string | null>(null);
  const [deleteAreaTarget, setDeleteAreaTarget] = createSignal<
    ProjectArea | undefined
  >(undefined);

  let canvasViewportRef: HTMLDivElement | undefined;
  let dragOrigin:
    | { clientX: number; clientY: number; startX: number; startY: number }
    | undefined;

  createEffect(() => {
    void (async () => {
      const [loadedPrefs, loadedAreas] = await Promise.all([
        loadViewPreferences(props.host),
        loadProjectAreas(props.host),
      ]);
      if (props.host.context.signal.aborted) return;
      setPrefs(loadedPrefs);
      setAreas(loadedAreas);
      const map = new Map<string, boolean>();
      for (const id of loadedPrefs.collapsedIds) map.set(id, true);
      setOverrides(map);
    })();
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

  const areaNodeSet = createMemo(() => {
    const id = areaFilterId();
    if (id === 'all') return undefined;
    const area = areas().find((a) => a.id === id);
    return area ? new Set(area.nodeIds) : undefined;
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
    const byArea = areaNodeSet()
      ? scoped.filter((n) => areaNodeSet()?.has(n.id))
      : scoped;
    return prefs().activeOnly ? filterActive(byArea) : byArea;
  });

  const layout = createMemo(() =>
    layoutGraph(visibleNodes(), overrides(), {
      earlierSteps: (count) => t('ui_earlier_steps', { count }),
      clickToShow: () => t('ui_click_to_show'),
    })
  );

  const selected = createMemo(() => {
    const id = selectedId();
    if (!id) return undefined;
    return (
      layout().nodes.find((item) => item.node.id === id)?.node ??
      snapshot().nodes.find((n) => n.id === id)
    );
  });

  const selectedParent = createMemo(() => {
    const node = selected();
    if (!node?.parentId) return undefined;
    return snapshot().nodes.find((n) => n.id === node.parentId);
  });

  const selectedChildren = createMemo(() => {
    const node = selected();
    if (!node) return [];
    return snapshot().nodes.filter((n) => n.parentId === node.id);
  });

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

  const fitToView = () => {
    const rect = canvasViewportRef?.getBoundingClientRect();
    const width = rect && rect.width > 0 ? rect.width : 640;
    const height = rect && rect.height > 0 ? rect.height : 380;
    const next = computeFitTransform(layout(), width, height);
    setZoom(next.zoom);
    setPan({ x: next.panX, y: next.panY });
  };

  const resetView = () => {
    setZoom(1);
    setPan({ x: 16, y: 16 });
  };

  const handleNodeSelect = (node: GraphNode) => {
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
    setSelectedId(node.id);
  };

  const handleOpenSource = async (node: GraphNode) => {
    setNavError(undefined);
    try {
      await openNodeSource(props.host, node);
    } catch {
      setNavError(t('error_load_failed'));
    }
  };

  const areaForNode = (nodeId: string): ProjectArea | undefined =>
    areas().find((area) => area.nodeIds.includes(nodeId));

  const assignNodeToArea = async (nodeId: string, nextAreaId: string) => {
    const updated = areas().map((area) => {
      const without = area.nodeIds.filter((id) => id !== nodeId);
      if (area.id === nextAreaId) {
        return { ...area, nodeIds: [...without, nodeId] };
      }
      return { ...area, nodeIds: without };
    });
    const saved = await saveProjectAreas(props.host, updated);
    setAreas(saved);
    toast.success(t('toast_area_saved'));
  };

  const openNewArea = () => {
    setEditingAreaId('new');
    setAreaName('');
    setAreaDesc('');
    setAreaFormError(null);
  };

  const openEditArea = (area: ProjectArea) => {
    setEditingAreaId(area.id);
    setAreaName(area.name);
    setAreaDesc(area.description ?? '');
    setAreaFormError(null);
  };

  const saveAreaForm = async () => {
    const trimmed = areaName().trim();
    const editId = editingAreaId();
    if (!editId) return;
    if (trimmed.length === 0) {
      setAreaFormError(t('error_area_name_required'));
      return;
    }
    const desc = areaDesc().trim();
    const nextAreas =
      editId === 'new'
        ? [
            ...areas(),
            {
              id: `area-${Date.now()}`,
              name: trimmed,
              ...(desc.length > 0 ? { description: desc } : {}),
              nodeIds: [],
            },
          ]
        : areas().map((area) =>
            area.id === editId
              ? {
                  ...area,
                  name: trimmed,
                  description: desc.length > 0 ? desc : undefined,
                }
              : area
          );
    const saved = await saveProjectAreas(props.host, nextAreas);
    setAreas(saved);
    setEditingAreaId(null);
    setAreaFormError(null);
    toast.success(t('toast_area_saved'));
  };

  const confirmDeleteArea = async () => {
    const target = deleteAreaTarget();
    if (!target) return;
    setDeleteAreaTarget(undefined);
    const nextAreas = areas().filter((area) => area.id !== target.id);
    const saved = await saveProjectAreas(props.host, nextAreas);
    setAreas(saved);
    if (areaFilterId() === target.id) setAreaFilterId('all');
    toast.success(t('toast_area_deleted'));
  };

  const handlePointerDown = (event: PointerEvent) => {
    if (event.button !== 0) return;
    const target = event.target as Element | null;
    if (target?.closest('[data-graph-node-shape]')) return;
    dragOrigin = {
      clientX: event.clientX,
      clientY: event.clientY,
      startX: pan().x,
      startY: pan().y,
    };
    (event.currentTarget as HTMLElement).setPointerCapture?.(event.pointerId);
  };

  const handlePointerMove = (event: PointerEvent) => {
    if (!dragOrigin) return;
    setPan({
      x: dragOrigin.startX + (event.clientX - dragOrigin.clientX),
      y: dragOrigin.startY + (event.clientY - dragOrigin.clientY),
    });
  };

  const handlePointerUp = () => {
    dragOrigin = undefined;
  };

  const handleWheel = (event: WheelEvent) => {
    if (!event.ctrlKey && !event.metaKey) return;
    event.preventDefault();
    const delta = event.deltaY < 0 ? 0.15 : -0.15;
    setZoom((z) =>
      Math.max(0.35, Math.min(2.5, Number((z + delta).toFixed(2))))
    );
  };

  const areaFilterOptions = createMemo(() => [
    { id: 'all', name: t('areas_filter_all') },
    ...areas().map((a) => ({ id: a.id, name: a.name })),
  ]);

  const assignOptions = createMemo(() => [
    { id: '', name: t('areas_unassigned') },
    ...areas().map((a) => ({ id: a.id, name: a.name })),
  ]);

  const isEdgeHighlighted = (fromId: string, toId: string) => {
    const id = selectedId();
    return Boolean(id && (fromId === id || toId === id));
  };

  return (
    <SplitPanel
      class="size-full min-h-0 text-sm"
      data-testid="agent-graph-panel"
      aria-label={t('aria_graph_region')}
    >
      <Show
        when={hasPermission()}
        fallback={
          <SplitPanel.Body class="p-4">
            <div role="alert" data-testid="agent-graph-no-permission">
              <Card variant="outlined" class="border-edge-muted p-4">
                <EmptyStatePanel centered title={t('error_no_permission')}>
                  <p class="text-sm text-ink-muted">
                    {t('error_no_permission')}
                  </p>
                </EmptyStatePanel>
              </Card>
            </div>
          </SplitPanel.Body>
        }
      >
        <SplitPanel.Header class="flex flex-wrap items-center gap-2 py-2">
          <Tabs
            aria-label={t('aria_view_mode')}
            size="xs"
            value={viewMode()}
            onChange={(value: ViewMode) => setViewMode(value)}
            options={[
              { value: 'canvas', label: t('ui_view_canvas') },
              { value: 'list', label: t('ui_view_list') },
              {
                value: 'areas',
                label: t('ui_view_areas'),
                count: areas().length || undefined,
              },
            ]}
          />
          <Button
            size="xs"
            variant={prefs().activeOnly ? 'accent' : 'outline'}
            aria-label={t('aria_toggle_active')}
            onClick={() => {
              void toggleActiveOnly();
            }}
          >
            {prefs().activeOnly ? t('ui_filter_active') : t('ui_filter_all')}
          </Button>
          <Button
            size="xs"
            variant="outline"
            aria-label={t('aria_toggle_color')}
            onClick={() => {
              void toggleColorBy();
            }}
          >
            {prefs().colorBy === 'type'
              ? t('setting_color-by_type')
              : t('setting_color-by_status')}
          </Button>

          <Show when={areas().length > 0 && viewMode() !== 'areas'}>
            <Select
              options={areaFilterOptions()}
              optionValue="id"
              optionTextValue="name"
              aria-label={t('aria_filter_area')}
              value={
                areaFilterOptions().find((a) => a.id === areaFilterId()) ??
                areaFilterOptions()[0]
              }
              onChange={(opt: { id: string; name: string } | null) => {
                setAreaFilterId(opt?.id ?? 'all');
              }}
            >
              <Select.Trigger class="h-7 w-36 text-xs">
                <Select.Value>
                  {(state?: {
                    selectedOption?: () => { id: string; name: string };
                  }) => state?.selectedOption?.()?.name}
                </Select.Value>
                <Select.Icon />
              </Select.Trigger>
              <Select.Content>
                <Select.Listbox />
              </Select.Content>
            </Select>
          </Show>

          <div class="ml-auto flex flex-wrap items-center gap-1.5">
            <Show when={viewMode() === 'canvas'}>
              <Button
                size="xs"
                variant="outline"
                aria-label={t('aria_zoom_out')}
                onClick={() =>
                  setZoom((z) => Math.max(0.35, Number((z - 0.2).toFixed(2))))
                }
              >
                {t('ui_zoom_out')}
              </Button>
              <Badge size="xs" variant="secondary">
                {t('ui_zoom_percent', { percent: Math.round(zoom() * 100) })}
              </Badge>
              <Button
                size="xs"
                variant="outline"
                aria-label={t('aria_zoom_in')}
                onClick={() =>
                  setZoom((z) => Math.min(2.5, Number((z + 0.2).toFixed(2))))
                }
              >
                {t('ui_zoom_in')}
              </Button>
              <Button
                size="xs"
                variant="outline"
                aria-label={t('aria_fit_to_view')}
                onClick={fitToView}
              >
                {t('ui_fit_to_view')}
              </Button>
              <Button size="xs" variant="ghost" onClick={resetView}>
                {t('ui_reset_view')}
              </Button>
            </Show>
            <Badge size="xs" variant="outline">
              {t('ui_node_count', { count: visibleNodes().length })}
            </Badge>
          </div>
        </SplitPanel.Header>

        <SplitPanel.Body class="flex min-h-0 flex-1 flex-col overflow-hidden p-3">
          <Show when={snapshot().truncated}>
            <Card
              variant="outlined"
              class="mb-2 border-edge-muted px-3 py-1.5 text-xs text-ink-muted"
              role="status"
            >
              {t('state_truncated', { count: snapshot().nodes.length })}
            </Card>
          </Show>

          <Show when={viewMode() === 'areas'}>
            <div
              class="flex min-h-0 flex-1 flex-col gap-3 overflow-auto"
              data-testid="agent-graph-areas"
            >
              <div class="flex items-center justify-between gap-2">
                <div class="flex items-center gap-2">
                  <h4 class="text-sm font-semibold text-ink">
                    {t('areas_title')}
                  </h4>
                  <CountBadge count={areas().length} variant="neutral" />
                </div>
                <Button size="xs" variant="primary" onClick={openNewArea}>
                  {t('areas_add')}
                </Button>
              </div>

              <Show when={editingAreaId() !== null}>
                <Card
                  variant="filled"
                  class="flex flex-col gap-2.5 border-edge-muted bg-surface p-3"
                >
                  <TextField value={areaName()} onChange={setAreaName}>
                    <TextField.Label>{t('areas_name_label')}</TextField.Label>
                    <TextField.Input
                      placeholder={t('areas_name_placeholder')}
                    />
                  </TextField>
                  <TextField value={areaDesc()} onChange={setAreaDesc}>
                    <TextField.Label>{t('areas_desc_label')}</TextField.Label>
                    <TextField.Input
                      placeholder={t('areas_desc_placeholder')}
                    />
                  </TextField>
                  <Show when={areaFormError()}>
                    {(err) => (
                      <p class="text-xs text-failure" role="alert">
                        {err()}
                      </p>
                    )}
                  </Show>
                  <div class="flex justify-end gap-2">
                    <Button
                      size="xs"
                      variant="ghost"
                      onClick={() => setEditingAreaId(null)}
                    >
                      {t('areas_cancel')}
                    </Button>
                    <Button
                      size="xs"
                      variant="primary"
                      onClick={() => {
                        void saveAreaForm();
                      }}
                    >
                      {t('areas_save')}
                    </Button>
                  </div>
                </Card>
              </Show>

              <Show
                when={areas().length > 0}
                fallback={
                  <EmptyStatePanel centered title={t('areas_empty')}>
                    <p class="text-sm text-ink-muted">{t('areas_empty')}</p>
                  </EmptyStatePanel>
                }
              >
                <div class="flex flex-col gap-2">
                  <For each={areas()}>
                    {(area) => (
                      <Card
                        variant="outlined"
                        class="border-edge-muted p-3"
                        data-area-id={area.id}
                      >
                        <Card.Header class="gap-1 p-0">
                          <div class="flex items-center justify-between gap-2">
                            <span class="text-sm font-medium text-ink">
                              {area.name}
                            </span>
                            <Badge size="xs" variant="secondary">
                              {t('areas_node_count', {
                                count: area.nodeIds.length,
                              })}
                            </Badge>
                          </div>
                        </Card.Header>
                        <Show when={area.description}>
                          {(desc) => (
                            <Card.Body class="p-0 pt-1 text-xs text-ink-muted">
                              {desc()}
                            </Card.Body>
                          )}
                        </Show>
                        <Card.Footer class="mt-2 flex items-center justify-end gap-1.5 border-t border-edge-divider p-0 pt-2">
                          <Button
                            size="xs"
                            variant="outline"
                            onClick={() => openEditArea(area)}
                          >
                            {t('areas_edit')}
                          </Button>
                          <Button
                            size="xs"
                            variant="danger-ghost"
                            onClick={() => setDeleteAreaTarget(area)}
                          >
                            {t('areas_delete')}
                          </Button>
                        </Card.Footer>
                      </Card>
                    )}
                  </For>
                </div>
              </Show>
            </div>
          </Show>

          <Show when={viewMode() !== 'areas'}>
            <Show
              when={layout().nodes.length > 0}
              fallback={
                <EmptyStatePanel centered title={t('ui_empty')}>
                  <p class="text-sm text-ink-muted">{t('ui_empty')}</p>
                </EmptyStatePanel>
              }
            >
              <div class="grid min-h-0 flex-1 gap-3 md:grid-cols-[minmax(0,1fr)_280px]">
                <div class="flex min-h-0 flex-col gap-2 overflow-hidden">
                  <Show when={viewMode() === 'canvas'}>
                    <div
                      ref={canvasViewportRef}
                      class="relative min-h-64 flex-1 overflow-hidden rounded-lg border border-edge-muted bg-inset"
                      data-testid="agent-graph-canvas"
                      onPointerDown={handlePointerDown}
                      onPointerMove={handlePointerMove}
                      onPointerUp={handlePointerUp}
                      onPointerCancel={handlePointerUp}
                      onWheel={handleWheel}
                    >
                      <svg
                        role="img"
                        aria-label={t('aria_graph_canvas')}
                        class="size-full select-none"
                        viewBox={`0 0 ${Math.max(layout().width, 320)} ${Math.max(layout().height, 160)}`}
                      >
                        <g
                          transform={`translate(${pan().x}, ${pan().y}) scale(${zoom()})`}
                        >
                          <For each={layout().edges}>
                            {(edge) => {
                              const x1 = edge.from.x + NODE_WIDTH;
                              const y1 = edge.from.y + NODE_HEIGHT / 2;
                              const x2 = edge.to.x;
                              const y2 = edge.to.y + NODE_HEIGHT / 2;
                              const mid = (x1 + x2) / 2;
                              const active = () =>
                                isEdgeHighlighted(
                                  edge.from.node.id,
                                  edge.to.node.id
                                );
                              return (
                                <path
                                  d={`M ${x1} ${y1} C ${mid} ${y1}, ${mid} ${y2}, ${x2} ${y2}`}
                                  fill="none"
                                  stroke={
                                    active()
                                      ? 'var(--color-accent)'
                                      : 'currentColor'
                                  }
                                  stroke-opacity={active() ? '0.9' : '0.35'}
                                  stroke-width={active() ? '2.2' : '1.5'}
                                  data-edge-id={edge.id}
                                />
                              );
                            }}
                          </For>

                          <For each={layout().nodes}>
                            {(item) => {
                              const isSelected = () =>
                                selectedId() === item.node.id;
                              return (
                                <g
                                  data-graph-node-shape=""
                                  data-svg-node-id={item.node.id}
                                  transform={`translate(${item.x}, ${item.y})`}
                                  onClick={() => handleNodeSelect(item.node)}
                                >
                                  <rect
                                    width={NODE_WIDTH}
                                    height={NODE_HEIGHT}
                                    rx="10"
                                    fill={svgFillForNode(
                                      item.node,
                                      isSelected()
                                    )}
                                    stroke={svgStrokeForNode(
                                      item.node,
                                      prefs().colorBy,
                                      isSelected()
                                    )}
                                    stroke-width={isSelected() ? '2' : '1.25'}
                                    stroke-dasharray={
                                      item.node.kind === 'more'
                                        ? '4 3'
                                        : undefined
                                    }
                                  />
                                  <text
                                    x="12"
                                    y="24"
                                    font-size="13"
                                    font-weight="600"
                                    fill="var(--color-ink)"
                                  >
                                    {item.node.label.slice(0, 28)}
                                  </text>
                                  <text
                                    x="12"
                                    y="42"
                                    font-size="11"
                                    fill="var(--color-ink-muted)"
                                  >
                                    {`${t(kindKey(item.node.kind))} - ${t(statusKey(item.node.status))}`}
                                  </text>
                                </g>
                              );
                            }}
                          </For>
                        </g>
                      </svg>
                    </div>
                  </Show>

                  <ul
                    class="flex max-h-48 flex-col gap-1 overflow-auto"
                    data-testid="agent-graph-nodes"
                  >
                    <For each={layout().nodes}>
                      {(item) => (
                        <li data-node-id={item.node.id}>
                          <Card
                            variant={
                              selectedId() === item.node.id
                                ? 'filled'
                                : 'outlined'
                            }
                            class="border-edge-muted px-2 py-1.5"
                          >
                            <div class="flex items-center justify-between gap-2">
                              <Button
                                size="xs"
                                variant="ghost"
                                class="min-w-0 flex-1 justify-start"
                                aria-label={t('aria_select_node', {
                                  label: item.node.label,
                                })}
                                onClick={() => handleNodeSelect(item.node)}
                              >
                                <span class="truncate font-medium text-ink">
                                  {item.node.label}
                                </span>
                              </Button>
                              <div class="flex shrink-0 items-center gap-1">
                                <Badge
                                  size="xs"
                                  variant={kindBadgeVariant(item.node.kind)}
                                >
                                  {t(kindKey(item.node.kind))}
                                </Badge>
                                <Badge
                                  size="xs"
                                  variant={statusBadgeVariant(item.node.status)}
                                >
                                  {t(statusKey(item.node.status))}
                                </Badge>
                              </div>
                            </div>
                          </Card>
                        </li>
                      )}
                    </For>
                  </ul>
                </div>

                <Card
                  variant="filled"
                  class="flex min-h-0 flex-col gap-2.5 overflow-auto border-edge-muted bg-surface p-3"
                  data-testid="agent-graph-details"
                  aria-label={t('aria_node_details')}
                >
                  <Show
                    when={selected()}
                    fallback={
                      <p class="text-xs text-ink-muted">
                        {t('inspector_no_selection')}
                      </p>
                    }
                  >
                    {(node) => (
                      <>
                        <div class="flex flex-col gap-1">
                          <div class="text-sm font-semibold text-ink">
                            {node().label}
                          </div>
                          <div class="flex flex-wrap items-center gap-1.5">
                            <Badge
                              size="xs"
                              variant={kindBadgeVariant(node().kind)}
                            >
                              {t(kindKey(node().kind))}
                            </Badge>
                            <Badge
                              size="xs"
                              variant={statusBadgeVariant(node().status)}
                            >
                              {t(statusKey(node().status))}
                            </Badge>
                          </div>
                        </div>

                        <div class="flex flex-col gap-1 text-xs text-ink-muted">
                          <Show when={node().sessionId}>
                            {(sid) => (
                              <div class="truncate">
                                {t('inspector_session')}: {sid()}
                              </div>
                            )}
                          </Show>
                          <Show when={node().taskId}>
                            {(tid) => (
                              <div class="truncate">
                                {t('inspector_task')}: {tid()}
                              </div>
                            )}
                          </Show>
                          <Show when={node().startedAt}>
                            {(at) => (
                              <div>
                                {t('inspector_started')}: {at()}
                              </div>
                            )}
                          </Show>
                          <Show when={node().completedAt}>
                            {(at) => (
                              <div>
                                {t('inspector_completed')}: {at()}
                              </div>
                            )}
                          </Show>
                        </div>

                        <Show when={selectedParent()}>
                          {(parent) => (
                            <div class="flex flex-col gap-1">
                              <span class="text-xs font-medium text-ink">
                                {t('inspector_parent')}
                              </span>
                              <Button
                                size="xs"
                                variant="outline"
                                onClick={() => setSelectedId(parent().id)}
                              >
                                {parent().label}
                              </Button>
                            </div>
                          )}
                        </Show>

                        <Show when={selectedChildren().length > 0}>
                          <div class="flex flex-col gap-1">
                            <span class="text-xs font-medium text-ink">
                              {t('inspector_children')}
                            </span>
                            <div class="flex flex-col gap-1">
                              <For each={selectedChildren()}>
                                {(child) => (
                                  <Button
                                    size="xs"
                                    variant="ghost"
                                    class="justify-start"
                                    onClick={() => setSelectedId(child.id)}
                                  >
                                    {child.label}
                                  </Button>
                                )}
                              </For>
                            </div>
                          </div>
                        </Show>

                        <Show when={areas().length > 0}>
                          <div class="flex flex-col gap-1">
                            <span class="text-xs font-medium text-ink">
                              {t('areas_assign_label')}
                            </span>
                            <Select
                              options={assignOptions()}
                              optionValue="id"
                              optionTextValue="name"
                              aria-label={t('areas_assign_label')}
                              value={
                                assignOptions().find(
                                  (a) =>
                                    a.id === (areaForNode(node().id)?.id ?? '')
                                ) ?? assignOptions()[0]
                              }
                              onChange={(
                                opt: { id: string; name: string } | null
                              ) => {
                                void assignNodeToArea(node().id, opt?.id ?? '');
                              }}
                            >
                              <Select.Trigger class="h-7 text-xs">
                                <Select.Value>
                                  {(state?: {
                                    selectedOption?: () => {
                                      id: string;
                                      name: string;
                                    };
                                  }) => state?.selectedOption?.()?.name}
                                </Select.Value>
                                <Select.Icon />
                              </Select.Trigger>
                              <Select.Content>
                                <Select.Listbox />
                              </Select.Content>
                            </Select>
                          </div>
                        </Show>

                        <Button
                          size="xs"
                          variant="primary"
                          data-testid="agent-graph-open-source"
                          aria-label={t('aria_open_source')}
                          onClick={() => {
                            void handleOpenSource(node());
                          }}
                        >
                          {t('action_open_source')}
                        </Button>

                        <Show when={navError()}>
                          {(err) => (
                            <p class="text-xs text-failure" role="alert">
                              {err()}
                            </p>
                          )}
                        </Show>
                      </>
                    )}
                  </Show>
                </Card>
              </div>
            </Show>
          </Show>
        </SplitPanel.Body>

        <ConfirmDialog
          open={deleteAreaTarget() !== undefined}
          onOpenChange={(open: boolean) => {
            if (!open) setDeleteAreaTarget(undefined);
          }}
          tone="danger"
          title={t('areas_confirm_delete_title', {
            name: deleteAreaTarget()?.name ?? '',
          })}
          body={t('areas_confirm_delete_body')}
          confirmLabel={t('areas_delete')}
          cancelLabel={t('areas_cancel')}
          onConfirm={() => {
            void confirmDeleteArea();
          }}
        />
      </Show>
    </SplitPanel>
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
  const t = useHostTranslate(props.host);
  const windowHours = useHostSetting<number>(props.host, 'window-hours', 12);
  const maxSessions = useHostSetting<number>(props.host, 'max-sessions', 20);
  const turnsPerSession = useHostSetting<number>(
    props.host,
    'turns-per-session',
    3
  );
  const colorBy = useHostSetting<string>(props.host, 'color-by', 'type');

  const updateNumberSetting = async (
    setter: (next: number) => Promise<void>,
    raw: string,
    min: number,
    max: number
  ) => {
    const parsed = Number(raw);
    if (!Number.isFinite(parsed)) return;
    await setter(Math.min(max, Math.max(min, Math.round(parsed))));
    toast.success(t('toast_settings_saved'));
  };

  return (
    <Panel
      class="size-full"
      data-testid="agent-graph-settings"
      aria-label={t('aria_settings_region')}
    >
      <Panel.Header>
        <h3 class="text-sm font-semibold text-ink">{t('panel_settings')}</h3>
      </Panel.Header>
      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <p class="text-xs text-ink-muted">{t('help_collapsed')}</p>
        <Card variant="outlined" class="flex flex-col gap-3 p-3">
          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink">
              {t('setting_window-hours_label')}
            </span>
            <Input
              size="sm"
              type="number"
              min={1}
              max={168}
              aria-label={t('setting_window-hours_label')}
              value={String(windowHours.value())}
              onChange={(event: Event) => {
                void updateNumberSetting(
                  windowHours.set,
                  (event.currentTarget as HTMLInputElement).value,
                  1,
                  168
                );
              }}
            />
            <span class="text-xs text-ink-muted">
              {t('setting_window-hours_help')}
            </span>
          </div>

          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink">
              {t('setting_max-sessions_label')}
            </span>
            <Input
              size="sm"
              type="number"
              min={1}
              max={100}
              aria-label={t('setting_max-sessions_label')}
              value={String(maxSessions.value())}
              onChange={(event: Event) => {
                void updateNumberSetting(
                  maxSessions.set,
                  (event.currentTarget as HTMLInputElement).value,
                  1,
                  100
                );
              }}
            />
            <span class="text-xs text-ink-muted">
              {t('setting_max-sessions_help')}
            </span>
          </div>

          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink">
              {t('setting_turns-per-session_label')}
            </span>
            <Input
              size="sm"
              type="number"
              min={1}
              max={20}
              aria-label={t('setting_turns-per-session_label')}
              value={String(turnsPerSession.value())}
              onChange={(event: Event) => {
                void updateNumberSetting(
                  turnsPerSession.set,
                  (event.currentTarget as HTMLInputElement).value,
                  1,
                  20
                );
              }}
            />
            <span class="text-xs text-ink-muted">
              {t('setting_turns-per-session_help')}
            </span>
          </div>

          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink">
              {t('setting_color-by_label')}
            </span>
            <Tabs
              aria-label={t('setting_color-by_label')}
              size="xs"
              value={colorBy.value()}
              onChange={(value: string) => {
                void colorBy.set(value).then(() => {
                  toast.success(t('toast_settings_saved'));
                });
              }}
              options={[
                { value: 'type', label: t('setting_color-by_type') },
                { value: 'status', label: t('setting_color-by_status') },
              ]}
            />
            <span class="text-xs text-ink-muted">
              {t('setting_color-by_help')}
            </span>
          </div>
        </Card>
      </Panel.Body>
    </Panel>
  );
}
