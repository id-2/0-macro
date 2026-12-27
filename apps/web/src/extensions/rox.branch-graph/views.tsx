import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  CountBadge,
  DiffView,
  EmptyStatePanel,
  Input,
  Panel,
  SplitPanel,
  Tabs,
  useHostSetting,
  useHostStorage,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import { createMemo, createSignal, For, Show } from 'solid-js';
import {
  BRANCH_GRAPH_KEY,
  type CommitNodeInput,
  filterCommits,
  layoutCommitDag,
} from './model';

const ROW_HEIGHT = 44;
const LANE_WIDTH = 20;
const PADDING_X = 16;

function laneCenterX(lane: number): number {
  return PADDING_X + lane * LANE_WIDTH;
}

function rowCenterY(row: number): number {
  return row * ROW_HEIGHT + ROW_HEIGHT / 2;
}

export function GraphPanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const maxCommits = useHostSetting<number>(props.host, 'max-commits', 60);
  const showRemote = useHostSetting<boolean>(
    props.host,
    'show-remote-refs',
    true
  );
  const commitsState = useHostStorage<CommitNodeInput[]>(
    props.host,
    BRANCH_GRAPH_KEY,
    []
  );
  const [query, setQuery] = createSignal('');
  const [refMode, setRefMode] = createSignal<'all' | 'local' | 'remote'>('all');
  const [selectedSha, setSelectedSha] = createSignal<string | null>(null);
  const [diffStyle, setDiffStyle] = createSignal<'unified' | 'split'>(
    'unified'
  );

  const filtered = createMemo(() =>
    filterCommits(
      commitsState.value() ?? [],
      query(),
      refMode(),
      showRemote.value()
    )
  );
  const layout = createMemo(() =>
    layoutCommitDag(filtered(), maxCommits.value())
  );
  const selectedCommit = createMemo(() => {
    const nodes = layout().nodes;
    const sha = selectedSha();
    if (!sha) return nodes[0]?.commit;
    return nodes.find((n) => n.commit.sha === sha)?.commit ?? nodes[0]?.commit;
  });

  const svgWidth = () =>
    Math.max(
      48,
      PADDING_X * 2 + Math.max(0, layout().laneCount - 1) * LANE_WIDTH
    );
  const svgHeight = () =>
    Math.max(ROW_HEIGHT, layout().nodes.length * ROW_HEIGHT);

  return (
    <Panel data-testid="branch-graph-panel" aria-label={t('panel_graph')}>
      <Panel.Header class="justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <h3 class="truncate text-sm font-medium text-ink">
            {t('panel_graph')}
          </h3>
          <CountBadge count={layout().nodes.length} variant="neutral" />
          <Show when={layout().hasCycle}>
            <Badge
              size="xs"
              variant="accent"
              data-testid="branch-graph-cycle-badge"
            >
              {t('label_cycle_detected', {
                count: layout().cycleCommits.length,
              })}
            </Badge>
          </Show>
        </div>
        <Button
          type="button"
          variant="ghost"
          size="xs"
          disabled={commitsState.loading()}
          onClick={() => {
            void commitsState.reload();
          }}
        >
          {t('action_refresh')}
        </Button>
      </Panel.Header>

      <Panel.Toolbar class="flex-wrap justify-between gap-2">
        <div class="min-w-44 flex-1">
          <Input
            type="search"
            size="sm"
            aria-label={t('label_search')}
            placeholder={t('label_search_placeholder')}
            value={query()}
            onInput={(e: InputEvent & { currentTarget: HTMLInputElement }) =>
              setQuery(e.currentTarget.value)
            }
          />
        </div>
        <Tabs
          size="xs"
          aria-label={t('panel_graph')}
          value={refMode()}
          options={[
            { value: 'all', label: t('filter_all') },
            { value: 'local', label: t('filter_local') },
            { value: 'remote', label: t('filter_remote') },
          ]}
          onChange={(next: 'all' | 'local' | 'remote') => setRefMode(next)}
        />
      </Panel.Toolbar>

      <Panel.Body class="min-h-0 p-3">
        <Show
          when={layout().nodes.length > 0}
          fallback={
            <EmptyStatePanel
              centered
              title={t('label_empty_title')}
              description={t('label_empty_description')}
            />
          }
        >
          <div class="grid h-full min-h-0 grid-cols-1 gap-3 md:grid-cols-12">
            <Card variant="outlined" class="overflow-y-auto md:col-span-6">
              <Card.Body class="flex p-2">
                <svg
                  width={svgWidth()}
                  height={svgHeight()}
                  viewBox={`0 0 ${svgWidth()} ${svgHeight()}`}
                  role="img"
                  aria-label={t('label_graph_aria')}
                  class="shrink-0 text-ink-muted"
                  data-testid="branch-graph-svg"
                >
                  <For each={layout().edges}>
                    {(edge) => {
                      const x1 = laneCenterX(edge.fromLane);
                      const y1 = rowCenterY(edge.fromRow);
                      const x2 = laneCenterX(edge.toLane);
                      const y2 = rowCenterY(edge.toRow);
                      const midY = (y1 + y2) / 2;
                      const d =
                        x1 === x2
                          ? `M ${x1} ${y1} L ${x2} ${y2}`
                          : `M ${x1} ${y1} C ${x1} ${midY}, ${x2} ${midY}, ${x2} ${y2}`;
                      return (
                        <path
                          d={d}
                          fill="none"
                          stroke="currentColor"
                          stroke-width={edge.isBackEdge ? 2 : 1.5}
                          stroke-dasharray={edge.isBackEdge ? '4 2' : undefined}
                        />
                      );
                    }}
                  </For>
                  <For each={layout().nodes}>
                    {(node) => {
                      const isSelected = () =>
                        selectedCommit()?.sha === node.commit.sha;
                      return (
                        <circle
                          cx={laneCenterX(node.lane)}
                          cy={rowCenterY(node.row)}
                          r={isSelected() ? 6 : node.isMerge ? 5 : 4}
                          fill="currentColor"
                          stroke="var(--color-surface, currentColor)"
                          stroke-width="1.5"
                        />
                      );
                    }}
                  </For>
                </svg>

                <ul class="min-w-0 flex-1">
                  <For each={layout().nodes}>
                    {(node) => {
                      const visibleRefs = () =>
                        showRemote.value()
                          ? node.commit.refs
                          : node.commit.refs.filter((r) => !r.isRemote);
                      return (
                        <li
                          class="flex h-11 items-center justify-between gap-2 px-2"
                          data-testid={`commit-row-${node.commit.sha}`}
                        >
                          <Button
                            type="button"
                            variant={
                              selectedCommit()?.sha === node.commit.sha
                                ? 'secondary'
                                : 'ghost'
                            }
                            size="xs"
                            class="min-w-0 flex-1 justify-start"
                            onClick={() => setSelectedSha(node.commit.sha)}
                          >
                            <span class="font-mono text-xs text-ink-subtle">
                              {node.commit.sha.slice(0, 7)}
                            </span>
                            <span class="truncate text-xs text-ink">
                              {node.commit.message}
                            </span>
                          </Button>
                          <div class="flex shrink-0 flex-wrap items-center justify-end gap-1">
                            <Show when={node.isMerge}>
                              <Badge size="xs" variant="outline">
                                {t('label_merge')}
                              </Badge>
                            </Show>
                            <For each={visibleRefs()}>
                              {(refBadge) => (
                                <div class="flex items-center gap-1">
                                  <Badge size="xs" variant="secondary">
                                    {refBadge.name}
                                  </Badge>
                                  <Show when={refBadge.ahead > 0}>
                                    <Badge size="xs" variant="success">
                                      {t('label_ahead', {
                                        count: refBadge.ahead,
                                      })}
                                    </Badge>
                                  </Show>
                                  <Show when={refBadge.behind > 0}>
                                    <Badge size="xs" variant="accent">
                                      {t('label_behind', {
                                        count: refBadge.behind,
                                      })}
                                    </Badge>
                                  </Show>
                                </div>
                              )}
                            </For>
                          </div>
                        </li>
                      );
                    }}
                  </For>
                </ul>
              </Card.Body>
            </Card>

            <div class="min-h-0 md:col-span-6">
              <Show
                when={selectedCommit()}
                fallback={
                  <EmptyStatePanel
                    centered
                    description={t('label_select_commit')}
                  />
                }
              >
                {(commit) => (
                  <SplitPanel.Root
                    class="rounded-xl border border-edge-muted"
                    data-testid="branch-graph-preview"
                  >
                    <SplitPanel.Header class="justify-between gap-2">
                      <div class="flex min-w-0 items-center gap-2">
                        <span class="font-mono text-xs text-ink-subtle">
                          {commit().sha.slice(0, 10)}
                        </span>
                        <span class="truncate text-xs font-medium text-ink">
                          {commit().message}
                        </span>
                      </div>
                      <span class="shrink-0 text-xs text-ink-muted">
                        {commit().author}
                      </span>
                    </SplitPanel.Header>
                    <SplitPanel.Body class="p-3">
                      <Show
                        when={
                          commit().patch && (commit().files?.length ?? 0) > 0
                        }
                        fallback={
                          <Card variant="outlined">
                            <Card.Body class="p-2.5 text-xs text-ink-muted">
                              {t('label_no_diff')}
                            </Card.Body>
                          </Card>
                        }
                      >
                        <DiffView.Root
                          files={commit().files ?? []}
                          patch={commit().patch ?? ''}
                          diffStyle={diffStyle()}
                        >
                          <div class="flex items-center justify-between gap-2">
                            <span class="text-xs font-medium text-ink">
                              {t('label_commit_preview')}
                            </span>
                            <div class="flex items-center gap-1">
                              <DiffView.StyleToggle
                                value={diffStyle()}
                                onChange={setDiffStyle}
                              />
                              <DiffView.CollapseAll iconOnly />
                            </div>
                          </div>
                          <div class="mt-2">
                            <DiffView.Stack />
                          </div>
                        </DiffView.Root>
                      </Show>
                    </SplitPanel.Body>
                  </SplitPanel.Root>
                )}
              </Show>
            </div>
          </div>
        </Show>
      </Panel.Body>
    </Panel>
  );
}

export function GraphHeaderAction(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  return (
    <Button
      type="button"
      variant="ghost"
      size="xs"
      data-testid="branch-graph-header-action"
      onClick={() => {
        void props.host.ui.open('graph-panel', props.target);
      }}
    >
      {t('action_open_graph')}
    </Button>
  );
}
