import { createSignal, For, Show } from 'solid-js';
import { getFeedCategoryLabel } from './feed-categories';
import {
  FEED_COMMENT_PRIVACY_LABELS,
  FEED_REACTION_EMOJIS,
  type FeedComment,
  type FeedCommentVisibility,
  type FeedItem,
  sanitizeCommentForViewer,
} from './use-feed-store';

export type FeedCardStreamProps = {
  items: readonly FeedItem[];
  comments: readonly FeedComment[];
  votesByItem: Record<string, -1 | 1>;
  likesByItem: Record<string, boolean>;
  reactionsByItem: Record<string, string[]>;
  bookmarks: readonly string[];
  viewerId: string;
  viewerName: string;
  isOrgAdmin: boolean;
  onVote: (itemId: string, direction: -1 | 1) => void;
  onToggleLike: (itemId: string) => void;
  onToggleReaction: (itemId: string, emoji: string) => void;
  onToggleBookmark: (itemId: string) => void;
  onAddComment: (input: {
    itemId: string;
    authorId: string;
    authorName: string;
    body: string;
    visibility: FeedCommentVisibility;
  }) => void;
};

const PRIVACY_MODES: readonly FeedCommentVisibility[] = [
  'public',
  'private_named',
  'private_anon',
];

function formatTimestamp(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString('ru-RU', {
    day: 'numeric',
    month: 'short',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export function FeedCardStream(props: FeedCardStreamProps) {
  const [expandedItemId, setExpandedItemId] = createSignal<string | null>(null);
  const [drafts, setDrafts] = createSignal<Record<string, string>>({});
  const [privacyByItem, setPrivacyByItem] = createSignal<
    Record<string, FeedCommentVisibility>
  >({});

  const getPrivacy = (itemId: string): FeedCommentVisibility =>
    privacyByItem()[itemId] ?? 'public';

  const submitComment = (itemId: string) => {
    const body = (drafts()[itemId] ?? '').trim();
    if (!body) return;
    props.onAddComment({
      itemId,
      authorId: props.viewerId,
      authorName: props.viewerName,
      body,
      visibility: getPrivacy(itemId),
    });
    setDrafts((prev) => ({ ...prev, [itemId]: '' }));
  };

  return (
    <div class="space-y-4 p-4" data-testid="feed-card-stream">
      <Show
        when={props.items.length > 0}
        fallback={
          <div class="rounded-xl border border-dashed border-edge-muted p-12 text-center text-sm text-ink-muted">
            Нет постов по выбранным фильтрам.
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
            const isExpanded = () => expandedItemId() === item.id;

            const visibleComments = () =>
              props.comments
                .filter((c) => c.itemId === item.id)
                .map((c) =>
                  sanitizeCommentForViewer(
                    c,
                    props.viewerId,
                    props.isOrgAdmin || item.authorId === props.viewerId
                  )
                )
                .filter((c): c is NonNullable<typeof c> => c !== null);

            return (
              <article
                class="rounded-xl border border-edge-muted/80 bg-surface p-4 shadow-sm"
                data-feed-card-id={item.id}
              >
                {/* Header */}
                <div class="flex items-start justify-between gap-3">
                  <div class="flex items-center gap-2.5">
                    <div class="flex size-9 items-center justify-center rounded-full bg-accent/10 text-xs font-semibold text-primary">
                      {item.sourceName.slice(0, 2).toUpperCase()}
                    </div>
                    <div>
                      <div class="flex flex-wrap items-center gap-1.5 text-sm">
                        <span class="font-semibold text-ink">
                          {item.sourceName}
                        </span>
                        <span class="text-xs text-ink-muted">
                          @{item.domain}
                        </span>
                        <span class="inline-flex items-center rounded-full border border-edge-muted/80 bg-hover/60 px-2 py-0.5 text-[10px] font-medium uppercase tracking-wide text-ink-muted">
                          {item.sourceType === 'org'
                            ? 'Организация'
                            : item.sourceType === 'user'
                              ? 'Участник'
                              : 'Rox'}
                        </span>
                      </div>
                      <div class="flex items-center gap-2 text-xs text-ink-muted">
                        <span>{formatTimestamp(item.createdAt)}</span>
                        <span>·</span>
                        <span>{getFeedCategoryLabel(item.categorySlug)}</span>
                      </div>
                    </div>
                  </div>

                  <button
                    type="button"
                    aria-label={
                      bookmarked()
                        ? `Remove bookmark ${item.title}`
                        : `Bookmark ${item.title}`
                    }
                    class={`rounded-md px-2 py-1 text-xs transition-colors ${
                      bookmarked()
                        ? 'bg-amber-500/10 text-amber-500'
                        : 'text-ink-muted hover:bg-hover hover:text-ink'
                    }`}
                    onClick={() => props.onToggleBookmark(item.id)}
                  >
                    {bookmarked() ? '★' : '☆'}
                  </button>
                </div>

                {/* Body */}
                <div class="mt-3 space-y-2">
                  <h3 class="text-base font-semibold leading-snug text-ink">
                    {item.title}
                  </h3>
                  <p class="text-sm leading-relaxed text-ink/85">
                    {item.summary}
                  </p>

                  <Show when={item.mediaUrl}>
                    {(url) => (
                      <div class="overflow-hidden rounded-lg border border-edge-muted/60 bg-hover/40">
                        <img
                          src={url()}
                          alt={item.title}
                          class="max-h-72 w-full object-cover"
                          loading="lazy"
                        />
                      </div>
                    )}
                  </Show>
                </div>

                {/* Actions */}
                <div class="mt-3 flex flex-wrap items-center gap-2 border-t border-edge-muted/60 pt-2.5 text-xs text-ink-muted">
                  <div class="inline-flex items-center gap-1 rounded-full border border-edge-muted/70 bg-panel px-1.5 py-0.5">
                    <button
                      type="button"
                      aria-label={`Upvote ${item.title}`}
                      class={
                        vote() === 1 ? 'text-orange-500' : 'hover:text-ink'
                      }
                      onClick={() => props.onVote(item.id, 1)}
                    >
                      ▲
                    </button>
                    <span class="min-w-5 text-center font-medium tabular-nums text-ink">
                      {score()}
                    </span>
                    <button
                      type="button"
                      aria-label={`Downvote ${item.title}`}
                      class={vote() === -1 ? 'text-sky-500' : 'hover:text-ink'}
                      onClick={() => props.onVote(item.id, -1)}
                    >
                      ▼
                    </button>
                  </div>

                  <button
                    type="button"
                    class={`inline-flex items-center gap-1 rounded-full border px-2 py-0.5 transition-colors ${
                      liked()
                        ? 'border-rose-500/40 bg-rose-500/10 text-rose-500'
                        : 'border-edge-muted/70 hover:bg-hover'
                    }`}
                    onClick={() => props.onToggleLike(item.id)}
                  >
                    <span>♥</span>
                    <span class="tabular-nums">{item.likes}</span>
                  </button>

                  <For each={FEED_REACTION_EMOJIS}>
                    {(emoji) => {
                      const active = () => activeReactions().includes(emoji);
                      const count = () => item.reactions[emoji] ?? 0;
                      return (
                        <button
                          type="button"
                          class={`inline-flex items-center gap-1 rounded-full border px-1.5 py-0.5 transition-colors ${
                            active()
                              ? 'border-accent/40 bg-accent/10 text-ink'
                              : 'border-edge-muted/60 hover:bg-hover'
                          }`}
                          onClick={() => props.onToggleReaction(item.id, emoji)}
                        >
                          <span>{emoji}</span>
                          <Show when={count() > 0}>
                            <span class="tabular-nums">{count()}</span>
                          </Show>
                        </button>
                      );
                    }}
                  </For>

                  <button
                    type="button"
                    class="ml-auto inline-flex items-center gap-1 rounded-md px-2 py-1 hover:bg-hover hover:text-ink"
                    onClick={() =>
                      setExpandedItemId((prev) =>
                        prev === item.id ? null : item.id
                      )
                    }
                  >
                    <span>💬</span>
                    <span class="tabular-nums">{visibleComments().length}</span>
                    <span>Комментарии</span>
                  </button>

                  <span class="inline-flex items-center gap-1 tabular-nums">
                    <span>👁</span>
                    {item.viewsCount}
                  </span>
                </div>

                {/* Expanded comments + 3-mode privacy composer */}
                <Show when={isExpanded()}>
                  <div class="mt-3 space-y-3 rounded-lg border border-edge-muted/70 bg-hover/30 p-3">
                    <div class="space-y-2">
                      <For each={visibleComments()}>
                        {(comment) => (
                          <div class="rounded-md border border-edge-muted/60 bg-panel px-3 py-2 text-xs">
                            <div class="flex flex-wrap items-center gap-2 text-ink-muted">
                              <span class="font-medium text-ink">
                                {comment.visibility === 'private_anon'
                                  ? 'Анонимный участник'
                                  : (comment.authorName ?? 'Участник')}
                              </span>
                              <span class="rounded-full bg-hover px-1.5 py-0.5 text-[10px]">
                                {
                                  FEED_COMMENT_PRIVACY_LABELS[
                                    comment.visibility
                                  ]
                                }
                              </span>
                              <span class="ml-auto">
                                {formatTimestamp(comment.createdAt)}
                              </span>
                            </div>
                            <p class="mt-1 text-[13px] text-ink/90">
                              {comment.body}
                            </p>
                          </div>
                        )}
                      </For>
                    </div>

                    <div class="space-y-2">
                      <div
                        class="flex flex-wrap gap-1.5"
                        role="radiogroup"
                        aria-label="Режим приватности комментария"
                      >
                        <For each={PRIVACY_MODES}>
                          {(mode) => (
                            <button
                              type="button"
                              role="radio"
                              aria-checked={getPrivacy(item.id) === mode}
                              class={`rounded-full border px-2.5 py-1 text-[11px] font-medium transition-colors ${
                                getPrivacy(item.id) === mode
                                  ? 'border-accent bg-accent text-white'
                                  : 'border-edge-muted bg-panel text-ink-muted hover:text-ink'
                              }`}
                              onClick={() =>
                                setPrivacyByItem((prev) => ({
                                  ...prev,
                                  [item.id]: mode,
                                }))
                              }
                            >
                              {FEED_COMMENT_PRIVACY_LABELS[mode]}
                            </button>
                          )}
                        </For>
                      </div>

                      <div class="flex gap-2">
                        <input
                          type="text"
                          value={drafts()[item.id] ?? ''}
                          placeholder="Добавить комментарий..."
                          class="flex-1 rounded-md border border-edge-muted bg-panel px-3 py-1.5 text-sm outline-none focus:border-accent"
                          onInput={(e) =>
                            setDrafts((prev) => ({
                              ...prev,
                              [item.id]: e.currentTarget.value,
                            }))
                          }
                          onKeyDown={(e) => {
                            if (e.key === 'Enter') {
                              e.preventDefault();
                              submitComment(item.id);
                            }
                          }}
                        />
                        <button
                          type="button"
                          class="rounded-md bg-accent px-3 py-1.5 text-xs font-medium text-white transition-opacity hover:opacity-90"
                          onClick={() => submitComment(item.id)}
                        >
                          Отправить
                        </button>
                      </div>
                    </div>
                  </div>
                </Show>
              </article>
            );
          }}
        </For>
      </Show>
    </div>
  );
}
