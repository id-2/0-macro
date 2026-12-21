import { For, Show } from 'solid-js';
import { getFeedCategoryLabel } from './feed-categories';
import {
  FEED_REACTION_EMOJIS,
  type FeedComment,
  type FeedItem,
  sanitizeCommentForViewer,
} from './use-feed-store';

export type FeedRssListProps = {
  items: readonly FeedItem[];
  comments: readonly FeedComment[];
  votesByItem: Record<string, -1 | 1>;
  likesByItem: Record<string, boolean>;
  reactionsByItem: Record<string, string[]>;
  bookmarks: readonly string[];
  viewerId: string;
  isOrgAdmin: boolean;
  onVote: (itemId: string, direction: -1 | 1) => void;
  onToggleLike: (itemId: string) => void;
  onToggleReaction: (itemId: string, emoji: string) => void;
  onToggleBookmark: (itemId: string) => void;
  onOpenItem?: (itemId: string) => void;
};

function formatShortDate(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleDateString('ru-RU', {
    day: 'numeric',
    month: 'short',
  });
}

export function FeedRssList(props: FeedRssListProps) {
  const visibleCommentCount = (item: FeedItem) =>
    props.comments.filter(
      (c) =>
        c.itemId === item.id &&
        sanitizeCommentForViewer(
          c,
          props.viewerId,
          props.isOrgAdmin || item.authorId === props.viewerId
        ) !== null
    ).length;

  return (
    <div class="divide-y divide-border/70" data-testid="feed-rss-list">
      <Show
        when={props.items.length > 0}
        fallback={
          <div class="px-4 py-12 text-center text-sm text-muted-foreground">
            Нет материалов по выбранным категориям.
          </div>
        }
      >
        <For each={props.items}>
          {(item) => {
            const vote = () => props.votesByItem[item.id];
            const score = () => item.upvotes - item.downvotes;
            const liked = () => Boolean(props.likesByItem[item.id]);
            const bookmarked = () => props.bookmarks.includes(item.id);
            const activeReactions = () => props.reactionsByItem[item.id] ?? [];

            return (
              <article
                class="group px-4 py-3.5 transition-colors hover:bg-muted/40"
                data-feed-item-id={item.id}
              >
                <div class="flex items-start gap-3">
                  {/* Reddit-style vote rail */}
                  <div class="flex w-9 shrink-0 flex-col items-center gap-0.5 rounded-md border border-border/60 bg-background/80 py-1 text-xs">
                    <button
                      type="button"
                      aria-label={`Upvote ${item.title}`}
                      class={`px-1 leading-none transition-colors ${
                        vote() === 1
                          ? 'text-orange-500'
                          : 'text-muted-foreground hover:text-foreground'
                      }`}
                      onClick={() => props.onVote(item.id, 1)}
                    >
                      ▲
                    </button>
                    <span class="font-medium tabular-nums">{score()}</span>
                    <button
                      type="button"
                      aria-label={`Downvote ${item.title}`}
                      class={`px-1 leading-none transition-colors ${
                        vote() === -1
                          ? 'text-sky-500'
                          : 'text-muted-foreground hover:text-foreground'
                      }`}
                      onClick={() => props.onVote(item.id, -1)}
                    >
                      ▼
                    </button>
                  </div>

                  {/* RSS body */}
                  <div class="min-w-0 flex-1 space-y-1.5">
                    <div class="flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted-foreground">
                      <span class="font-medium text-foreground">
                        {item.sourceName}
                      </span>
                      <span>·</span>
                      <span class="truncate">{item.domain}</span>
                      <span class="inline-flex items-center rounded-full border border-border/80 bg-muted/60 px-2 py-0.5 text-[11px] font-medium text-foreground/85">
                        {getFeedCategoryLabel(item.categorySlug)}
                      </span>
                      <span class="ml-auto tabular-nums">
                        {formatShortDate(item.createdAt)}
                      </span>
                    </div>

                    <button
                      type="button"
                      class="block text-left text-[15px] font-semibold leading-snug text-foreground transition-colors group-hover:text-primary"
                      onClick={() => props.onOpenItem?.(item.id)}
                    >
                      {item.title}
                    </button>

                    <p class="line-clamp-2 text-sm leading-relaxed text-muted-foreground">
                      {item.summary}
                    </p>

                    <div class="flex flex-wrap items-center gap-2 pt-1 text-xs text-muted-foreground">
                      <button
                        type="button"
                        aria-label={`Like ${item.title}`}
                        class={`inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 transition-colors ${
                          liked()
                            ? 'bg-rose-500/10 text-rose-500'
                            : 'hover:bg-muted hover:text-foreground'
                        }`}
                        onClick={() => props.onToggleLike(item.id)}
                      >
                        <span>♥</span>
                        <span class="tabular-nums">{item.likes}</span>
                      </button>

                      <div class="inline-flex items-center gap-1">
                        <For each={FEED_REACTION_EMOJIS}>
                          {(emoji) => {
                            const count = () => item.reactions[emoji] ?? 0;
                            const active = () =>
                              activeReactions().includes(emoji);
                            return (
                              <Show when={count() > 0 || active()}>
                                <button
                                  type="button"
                                  class={`inline-flex items-center gap-1 rounded-full border px-1.5 py-0.5 text-[11px] transition-colors ${
                                    active()
                                      ? 'border-primary/40 bg-primary/10 text-foreground'
                                      : 'border-border/70 hover:bg-muted'
                                  }`}
                                  onClick={() =>
                                    props.onToggleReaction(item.id, emoji)
                                  }
                                >
                                  <span>{emoji}</span>
                                  <span class="tabular-nums">{count()}</span>
                                </button>
                              </Show>
                            );
                          }}
                        </For>
                      </div>

                      <button
                        type="button"
                        class="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 hover:bg-muted hover:text-foreground"
                        onClick={() => props.onOpenItem?.(item.id)}
                      >
                        <span>💬</span>
                        <span class="tabular-nums">
                          {visibleCommentCount(item)}
                        </span>
                      </button>

                      <span class="inline-flex items-center gap-1 px-1 tabular-nums">
                        <span>👁</span>
                        {item.viewsCount}
                      </span>

                      <button
                        type="button"
                        aria-label={
                          bookmarked()
                            ? `Remove bookmark ${item.title}`
                            : `Bookmark ${item.title}`
                        }
                        class={`ml-auto inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 transition-colors ${
                          bookmarked()
                            ? 'bg-amber-500/10 text-amber-500'
                            : 'hover:bg-muted hover:text-foreground'
                        }`}
                        onClick={() => props.onToggleBookmark(item.id)}
                      >
                        <span>{bookmarked() ? '★' : '☆'}</span>
                        <span>
                          {bookmarked() ? 'В закладках' : 'Сохранить'}
                        </span>
                      </button>
                    </div>
                  </div>
                </div>
              </article>
            );
          }}
        </For>
      </Show>
    </div>
  );
}
