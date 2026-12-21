import { createMemo, For, Show } from 'solid-js';
import { getFeedCategoryLabel } from './feed-categories';
import { getVisibleFeedItems, useFeedStore } from './use-feed-store';

export type FeedDockPanelProps = {
  onOpenFullFeed?: () => void;
};

/**
 * Compact dockable right panel exported cleanly for Home Bento v4
 * (`Новостная лента` toggle in header).
 */
export function FeedDockPanel(props: FeedDockPanelProps) {
  const store = useFeedStore();

  const items = createMemo(() =>
    getVisibleFeedItems(store.state()).slice(0, 6)
  );

  return (
    <aside
      class="flex h-full flex-col rounded-xl border border-border/80 bg-card"
      data-testid="feed-dock-panel"
    >
      <div class="flex items-center justify-between gap-2 border-b border-border/70 px-3 py-2.5">
        <div class="min-w-0">
          <h3 class="truncate text-sm font-semibold text-foreground">
            Новостная лента
          </h3>
        </div>

        <div class="flex items-center gap-1">
          <button
            type="button"
            class={`rounded px-1.5 py-0.5 text-[11px] ${
              store.state().source === 'curated'
                ? 'bg-primary text-primary-foreground'
                : 'text-muted-foreground hover:bg-muted'
            }`}
            onClick={() => store.setSource('curated')}
          >
            Rox
          </button>
          <button
            type="button"
            class={`rounded px-1.5 py-0.5 text-[11px] ${
              store.state().source === 'community'
                ? 'bg-primary text-primary-foreground'
                : 'text-muted-foreground hover:bg-muted'
            }`}
            onClick={() => store.setSource('community')}
          >
            Комьюнити
          </button>
        </div>
      </div>

      <div class="flex-1 divide-y divide-border/60 overflow-y-auto">
        <Show
          when={items().length > 0}
          fallback={
            <div class="p-4 text-center text-xs text-muted-foreground">
              Нет свежих материалов.
            </div>
          }
        >
          <For each={items()}>
            {(item) => {
              const score = () => item.upvotes - item.downvotes;
              const vote = () => store.state().votesByItem[item.id];
              return (
                <div class="px-3 py-2.5 transition-colors hover:bg-muted/40">
                  <div class="flex items-center justify-between gap-2 text-[11px] text-muted-foreground">
                    <span class="truncate font-medium text-foreground/80">
                      {item.sourceName}
                    </span>
                    <span class="shrink-0 rounded-full bg-muted px-1.5 py-0.5 text-[10px]">
                      {getFeedCategoryLabel(item.categorySlug)}
                    </span>
                  </div>
                  <p class="mt-1 line-clamp-2 text-xs font-medium leading-snug text-foreground">
                    {item.title}
                  </p>
                  <div class="mt-1.5 flex items-center gap-2 text-[11px] text-muted-foreground">
                    <button
                      type="button"
                      class={
                        vote() === 1
                          ? 'text-orange-500'
                          : 'hover:text-foreground'
                      }
                      onClick={() => store.vote(item.id, 1)}
                    >
                      ▲
                    </button>
                    <span class="tabular-nums">{score()}</span>
                    <button
                      type="button"
                      class={
                        vote() === -1 ? 'text-sky-500' : 'hover:text-foreground'
                      }
                      onClick={() => store.vote(item.id, -1)}
                    >
                      ▼
                    </button>
                    <span class="ml-auto tabular-nums">
                      👁 {item.viewsCount}
                    </span>
                  </div>
                </div>
              );
            }}
          </For>
        </Show>
      </div>

      <Show when={props.onOpenFullFeed}>
        {(onOpen) => (
          <div class="border-t border-border/70 p-2">
            <button
              type="button"
              class="w-full rounded-md border border-border bg-background py-1.5 text-xs font-medium hover:bg-muted"
              onClick={onOpen()}
            >
              Открыть всю ленту
            </button>
          </div>
        )}
      </Show>
    </aside>
  );
}
