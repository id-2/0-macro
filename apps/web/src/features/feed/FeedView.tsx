import { createMemo, createSignal, For, Show } from 'solid-js';
import { FeedCardStream } from './FeedCardStream';
import { FeedCategoriesPage } from './FeedCategoriesPage';
import { FeedRssList } from './FeedRssList';
import { ALL_FEED_CATEGORIES, getFeedCategoryLabel } from './feed-categories';
import { getVisibleFeedItems, useFeedStore } from './use-feed-store';

export type FeedViewProps = {
  viewerId?: string;
  viewerName?: string;
  isOrgAdmin?: boolean;
};

export function FeedView(props: FeedViewProps) {
  const store = useFeedStore();
  const [activeTab, setActiveTab] = createSignal<
    'stream' | 'categories' | 'bookmarks'
  >('stream');
  const [composerOpen, setComposerOpen] = createSignal(false);
  const [postTitle, setPostTitle] = createSignal('');
  const [postSummary, setPostSummary] = createSignal('');
  const [postSourceType, setPostSourceType] = createSignal<'org' | 'user'>(
    'org'
  );
  const [postCategorySlug, setPostCategorySlug] = createSignal('engineering');

  const viewerId = () => props.viewerId ?? 'user-admin';
  const viewerName = () => props.viewerName ?? 'Workspace Admin';
  const isOrgAdmin = () => props.isOrgAdmin ?? true;

  const visibleItems = createMemo(() =>
    getVisibleFeedItems(store.state(), {
      bookmarksOnly: activeTab() === 'bookmarks',
    })
  );

  const handlePublish = () => {
    const title = postTitle().trim();
    const summary = postSummary().trim();
    if (!title || !summary) return;
    const cat = ALL_FEED_CATEGORIES.find((c) => c.slug === postCategorySlug());
    store.publishPost({
      sourceType: postSourceType(),
      sourceName:
        postSourceType() === 'org' ? 'Acme Product Org' : viewerName(),
      categoryGroup: cat?.group ?? 'department',
      categorySlug: postCategorySlug(),
      title,
      summary,
      authorId: viewerId(),
      authorName: viewerName(),
    });
    store.setSource('community');
    setPostTitle('');
    setPostSummary('');
    setComposerOpen(false);
  };

  return (
    <div
      class="flex h-full min-h-0 bg-background text-foreground"
      data-testid="rox-feed-view"
    >
      {/* Left sidebar */}
      <aside class="hidden w-64 shrink-0 flex-col gap-5 border-r border-border/80 bg-muted/20 p-4 md:flex">
        <div>
          <h1 class="text-base font-semibold tracking-tight">Rox Feed</h1>
          <p class="text-xs text-muted-foreground">
            Курируемые новости и комьюнити
          </p>
        </div>

        <nav class="space-y-1 text-sm">
          <button
            type="button"
            class={`flex w-full items-center justify-between rounded-md px-2.5 py-1.5 text-left transition-colors ${
              activeTab() === 'stream' && store.state().source === 'curated'
                ? 'bg-primary/10 font-medium text-primary'
                : 'hover:bg-muted'
            }`}
            onClick={() => {
              setActiveTab('stream');
              store.setSource('curated');
            }}
          >
            <span>Курируемая Rox</span>
          </button>

          <button
            type="button"
            class={`flex w-full items-center justify-between rounded-md px-2.5 py-1.5 text-left transition-colors ${
              activeTab() === 'stream' && store.state().source === 'community'
                ? 'bg-primary/10 font-medium text-primary'
                : 'hover:bg-muted'
            }`}
            onClick={() => {
              setActiveTab('stream');
              store.setSource('community');
            }}
          >
            <span>Комьюнити</span>
          </button>

          <button
            type="button"
            class={`flex w-full items-center justify-between rounded-md px-2.5 py-1.5 text-left transition-colors ${
              activeTab() === 'categories'
                ? 'bg-primary/10 font-medium text-primary'
                : 'hover:bg-muted'
            }`}
            onClick={() => setActiveTab('categories')}
          >
            <span>Категории</span>
            <span class="text-xs text-muted-foreground tabular-nums">
              {store.state().subscribedCategories.length}
            </span>
          </button>

          <button
            type="button"
            class={`flex w-full items-center justify-between rounded-md px-2.5 py-1.5 text-left transition-colors ${
              activeTab() === 'bookmarks'
                ? 'bg-primary/10 font-medium text-primary'
                : 'hover:bg-muted'
            }`}
            onClick={() => setActiveTab('bookmarks')}
          >
            <span>Закладки</span>
            <span class="text-xs text-muted-foreground tabular-nums">
              {store.state().bookmarks.length}
            </span>
          </button>
        </nav>

        <div class="space-y-2 border-t border-border/70 pt-4">
          <div class="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
            Подписки
          </div>
          <div class="flex flex-wrap gap-1.5">
            <For each={store.state().subscribedCategories}>
              {(slug) => (
                <button
                  type="button"
                  class="rounded-full border border-border/80 bg-background px-2 py-0.5 text-[11px] hover:bg-muted"
                  onClick={() => store.toggleCategory(slug)}
                  title="Убрать подписку"
                >
                  {getFeedCategoryLabel(slug)} ×
                </button>
              )}
            </For>
          </div>
        </div>

        <label class="mt-auto flex cursor-pointer items-center justify-between rounded-lg border border-border/70 bg-background px-3 py-2 text-xs">
          <span>Показывать на Главной</span>
          <input
            type="checkbox"
            checked={store.state().showOnHome}
            class="size-4 accent-primary"
            onChange={(e) => store.setShowOnHome(e.currentTarget.checked)}
          />
        </label>
      </aside>

      {/* Main content */}
      <main class="flex min-w-0 flex-1 flex-col">
        {/* Header bar */}
        <header class="flex flex-wrap items-center gap-2 border-b border-border/80 px-4 py-3">
          <div class="inline-flex rounded-lg border border-border bg-muted/40 p-0.5 text-xs">
            <button
              type="button"
              class={`rounded-md px-2.5 py-1 font-medium transition-colors ${
                store.state().source === 'curated'
                  ? 'bg-background text-foreground shadow-sm'
                  : 'text-muted-foreground hover:text-foreground'
              }`}
              onClick={() => {
                setActiveTab('stream');
                store.setSource('curated');
              }}
            >
              Курируемая Rox
            </button>
            <button
              type="button"
              class={`rounded-md px-2.5 py-1 font-medium transition-colors ${
                store.state().source === 'community'
                  ? 'bg-background text-foreground shadow-sm'
                  : 'text-muted-foreground hover:text-foreground'
              }`}
              onClick={() => {
                setActiveTab('stream');
                store.setSource('community');
              }}
            >
              Комьюнити
            </button>
          </div>

          <div class="inline-flex rounded-lg border border-border bg-muted/40 p-0.5 text-xs">
            <button
              type="button"
              class={`rounded-md px-2.5 py-1 font-medium transition-colors ${
                store.state().viewMode === 'rss'
                  ? 'bg-background text-foreground shadow-sm'
                  : 'text-muted-foreground hover:text-foreground'
              }`}
              onClick={() => store.setViewMode('rss')}
            >
              RSS
            </button>
            <button
              type="button"
              class={`rounded-md px-2.5 py-1 font-medium transition-colors ${
                store.state().viewMode === 'cards'
                  ? 'bg-background text-foreground shadow-sm'
                  : 'text-muted-foreground hover:text-foreground'
              }`}
              onClick={() => store.setViewMode('cards')}
            >
              Карточки
            </button>
          </div>

          <button
            type="button"
            class="rounded-md border border-border bg-background px-2.5 py-1 text-xs font-medium hover:bg-muted"
            onClick={() =>
              setActiveTab((prev) =>
                prev === 'categories' ? 'stream' : 'categories'
              )
            }
          >
            Категории
          </button>

          <button
            type="button"
            class="ml-auto rounded-md bg-primary px-3 py-1.5 text-xs font-medium text-primary-foreground hover:opacity-90"
            onClick={() => setComposerOpen((prev) => !prev)}
          >
            + Опубликовать
          </button>
        </header>

        {/* Inline publisher */}
        <Show when={composerOpen()}>
          <div class="border-b border-border/80 bg-muted/20 p-4">
            <div class="mx-auto max-w-3xl space-y-2.5">
              <div class="flex flex-wrap items-center gap-2 text-xs">
                <select
                  aria-label="Тип публикации"
                  value={postSourceType()}
                  class="rounded-md border border-border bg-background px-2 py-1"
                  onChange={(e) =>
                    setPostSourceType(e.currentTarget.value as 'org' | 'user')
                  }
                >
                  <option value="org">От организации</option>
                  <option value="user">Личный пост</option>
                </select>
                <select
                  aria-label="Категория публикации"
                  value={postCategorySlug()}
                  class="rounded-md border border-border bg-background px-2 py-1"
                  onChange={(e) => setPostCategorySlug(e.currentTarget.value)}
                >
                  <For each={ALL_FEED_CATEGORIES}>
                    {(cat) => <option value={cat.slug}>{cat.label}</option>}
                  </For>
                </select>
              </div>
              <input
                type="text"
                value={postTitle()}
                placeholder="Заголовок публикации..."
                class="w-full rounded-md border border-border bg-background px-3 py-1.5 text-sm outline-none focus:border-primary"
                onInput={(e) => setPostTitle(e.currentTarget.value)}
              />
              <textarea
                rows={2}
                value={postSummary()}
                placeholder="Краткое описание или новость..."
                class="w-full rounded-md border border-border bg-background px-3 py-1.5 text-sm outline-none focus:border-primary"
                onInput={(e) => setPostSummary(e.currentTarget.value)}
              />
              <div class="flex justify-end gap-2">
                <button
                  type="button"
                  class="rounded-md border border-border px-3 py-1 text-xs hover:bg-muted"
                  onClick={() => setComposerOpen(false)}
                >
                  Отмена
                </button>
                <button
                  type="button"
                  class="rounded-md bg-primary px-3 py-1 text-xs font-medium text-primary-foreground hover:opacity-90"
                  onClick={handlePublish}
                >
                  Опубликовать
                </button>
              </div>
            </div>
          </div>
        </Show>

        {/* Body */}
        <div class="min-h-0 flex-1 overflow-y-auto">
          <Show
            when={activeTab() === 'categories'}
            fallback={
              <Show
                when={store.state().viewMode === 'rss'}
                fallback={
                  <FeedCardStream
                    items={visibleItems()}
                    comments={store.state().comments}
                    votesByItem={store.state().votesByItem}
                    likesByItem={store.state().likesByItem}
                    reactionsByItem={store.state().reactionsByItem}
                    bookmarks={store.state().bookmarks}
                    viewerId={viewerId()}
                    viewerName={viewerName()}
                    isOrgAdmin={isOrgAdmin()}
                    onVote={store.vote}
                    onToggleLike={store.toggleLike}
                    onToggleReaction={store.toggleReaction}
                    onToggleBookmark={store.toggleBookmark}
                    onAddComment={store.addComment}
                  />
                }
              >
                <FeedRssList
                  items={visibleItems()}
                  comments={store.state().comments}
                  votesByItem={store.state().votesByItem}
                  likesByItem={store.state().likesByItem}
                  reactionsByItem={store.state().reactionsByItem}
                  bookmarks={store.state().bookmarks}
                  viewerId={viewerId()}
                  isOrgAdmin={isOrgAdmin()}
                  onVote={store.vote}
                  onToggleLike={store.toggleLike}
                  onToggleReaction={store.toggleReaction}
                  onToggleBookmark={store.toggleBookmark}
                  onOpenItem={(id) => {
                    store.addView(id);
                    store.setViewMode('cards');
                  }}
                />
              </Show>
            }
          >
            <FeedCategoriesPage
              subscribedCategories={store.state().subscribedCategories}
              onToggleCategory={store.toggleCategory}
              onBack={() => setActiveTab('stream')}
            />
          </Show>
        </div>
      </main>
    </div>
  );
}
