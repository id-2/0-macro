import { formatLocale, t } from '@app/lib/i18n';
import { Key } from '@solid-primitives/keyed';
import { createMemo, createUniqueId, For, Show } from 'solid-js';
import type { LayoutProps } from './BlockLayouts';
import { useBlockReferences } from './BlockReferences';
import { BlockScroll } from './BlockScroll';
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
  // Every edit of the document projects new rows. Lay out again only when the
  // blocks or links themselves changed: the layout is quadratic in blocks.
  const shape = createMemo(
    () => ({
      keys: graph().nodes.map((row) => row.key),
      links: graph().links,
    }),
    undefined,
    { equals: (a, b) => JSON.stringify(a) === JSON.stringify(b) }
  );
  const layout = createMemo(() => graphLayout(shape().keys, shape().links));
  const name = (row: BlockViewRow) =>
    row.text || t('markdownEditor.emptyBlock');
  // The arrows are drawn only for sight, so each block also names its targets.
  const targets = createMemo(() => {
    const names = new Map(graph().nodes.map((row) => [row.key, name(row)]));
    const byBlock = new Map<string, string[]>();
    for (const { from, to } of graph().links) {
      const target = names.get(to);
      if (target === undefined) continue;
      byBlock.set(from, [...(byBlock.get(from) ?? []), target]);
    }
    return byBlock;
  });
  // Two open graphs must not share one arrowhead definition.
  const arrow = createUniqueId();
  return (
    <>
      <div class="flex shrink-0 flex-wrap items-center gap-3 border-b border-edge-muted px-3 py-2 text-xs text-ink-muted">
        <span>
          {t('markdownEditor.viewGraphUnlinked', {
            count: graph().unlinked,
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
        <BlockScroll orientation="both" scrollbars="both">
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
                  id={arrow}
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
                    marker-end={`url(#${arrow})`}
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
                      {name(row())}
                    </button>
                    <Show when={targets().get(row().key)}>
                      {(names) => (
                        <span class="sr-only">
                          {t('markdownEditor.viewGraphLinksTo', {
                            blocks: new Intl.ListFormat(formatLocale()).format(
                              names()
                            ),
                          })}
                        </span>
                      )}
                    </Show>
                  </li>
                )}
              </Key>
            </ul>
          </div>
        </BlockScroll>
      </Show>
    </>
  );
}
