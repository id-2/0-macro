import { formatLocale, t } from '@app/lib/i18n';
import { Key } from '@solid-primitives/keyed';
import { Scroll } from '@ui';
import { createMemo, For, Show } from 'solid-js';
import type { LayoutProps } from './BlockLayouts';
import { useBlockReferences } from './BlockReferences';
import {
  GRAPH_NODE_HEIGHT,
  GRAPH_NODE_LIMIT,
  GRAPH_NODE_WIDTH,
  graphLayout,
  graphOf,
  graphSegments,
} from './block-graph';
import type { BlockViewRow } from './block-views';

/** The blocks that link to each other, drawn as a network of links. */
export function BlockGraph(
  props: LayoutProps & { rows: readonly BlockViewRow[] }
) {
  const references = useBlockReferences();
  const graph = createMemo(() =>
    graphOf(props.rows, references?.edges() ?? [])
  );
  const layout = createMemo(() =>
    graphLayout(
      graph().nodes.map((row) => row.key),
      graph().links
    )
  );
  return (
    <>
      <div class="flex shrink-0 flex-wrap items-center gap-3 border-b border-edge-muted px-3 py-2 text-xs text-ink-muted">
        <span>
          {t('markdownEditor.viewGraphUnlinked', {
            count: graph().unlinked.toLocaleString(formatLocale()),
          })}
        </span>
        <Show when={graph().truncated}>
          <span>
            {t('markdownEditor.viewGraphTruncated', {
              count: GRAPH_NODE_LIMIT,
            })}
          </span>
        </Show>
      </div>
      <Show
        when={graph().nodes.length}
        fallback={
          <p
            role="status"
            class="flex grow items-center justify-center p-4 text-sm text-ink-muted"
          >
            {t('markdownEditor.viewGraphEmpty')}
          </p>
        }
      >
        <Scroll orientation="both">
          <div
            class="relative"
            style={{
              width: `${layout().width}px`,
              height: `${layout().height}px`,
            }}
          >
            <svg
              aria-hidden="true"
              class="pointer-events-none absolute inset-0 text-edge-focus"
              width={layout().width}
              height={layout().height}
            >
              <defs>
                <marker
                  id="block-graph-arrow"
                  viewBox="0 0 10 10"
                  refX="10"
                  refY="5"
                  markerWidth="6"
                  markerHeight="6"
                  orient="auto-start-reverse"
                >
                  <path d="M 0 0 L 10 5 L 0 10 z" fill="currentColor" />
                </marker>
              </defs>
              <For each={graphSegments(graph().links, layout().positions)}>
                {(segment) => (
                  <line
                    {...segment}
                    stroke="currentColor"
                    stroke-opacity="0.5"
                    marker-end="url(#block-graph-arrow)"
                  />
                )}
              </For>
            </svg>
            <ul>
              <Key each={graph().nodes} by="key">
                {(row) => (
                  <li
                    class="absolute flex items-center rounded-lg border border-edge-muted bg-surface shadow-sm"
                    style={{
                      left: `${layout().positions.get(row().key)?.x ?? 0}px`,
                      top: `${layout().positions.get(row().key)?.y ?? 0}px`,
                      width: `${GRAPH_NODE_WIDTH}px`,
                      height: `${GRAPH_NODE_HEIGHT}px`,
                    }}
                  >
                    <button
                      type="button"
                      data-view-source=""
                      class="h-full min-w-0 grow truncate px-2 text-start text-sm"
                      classList={{ 'font-semibold': row().heading }}
                      onClick={() => props.onOpen(row())}
                    >
                      {row().text || t('markdownEditor.emptyBlock')}
                    </button>
                  </li>
                )}
              </Key>
            </ul>
          </div>
        </Scroll>
      </Show>
    </>
  );
}
