import { t } from '@app/lib/i18n';
import type { FeedCategory } from '@queries/rox-feed/rox-feed';
import { Key } from '@solid-primitives/keyed';
import { Button, cn } from '@ui';
import { Match, Show, Switch } from 'solid-js';
import { FeedNotice } from '../components/feed-notice';
import { FeedSkeleton } from '../components/feed-skeleton';
import { useFeed } from '../context/feed-context';
import { createFeedPosts } from '../primitives/feed-posts';
import { PostItem } from './post-item';

/** The posts of the current tab, or the ones the person saved. */
export function PostList(props: {
  saved: boolean;
  categories: readonly FeedCategory[];
}) {
  const feed = useFeed();
  const posts = createFeedPosts(() => props.saved);
  const ready = () => {
    const state = posts.state();
    return state.t === 'ready' ? state.posts : undefined;
  };
  const isFiltered = () =>
    !props.saved && feed.session().settings.categories.length > 0;

  const empty = () => {
    if (props.saved) {
      return { title: t('feed.savedNone'), hint: t('feed.savedNoneHint') };
    }
    if (isFiltered()) {
      return { title: t('feed.noneFiltered'), hint: undefined };
    }
    return feed.session().settings.tab === 'community'
      ? { title: t('feed.noneCommunity'), hint: t('feed.noneCommunityHint') }
      : { title: t('feed.none'), hint: t('feed.noneHint') };
  };

  return (
    <Switch>
      <Match when={posts.state().t === 'loading'}>
        <FeedSkeleton rows={6} />
      </Match>
      <Match when={posts.state().t === 'error'}>
        <FeedNotice
          title={t('feed.failed')}
          hint={t('feed.failedHint')}
          onRetry={posts.retry}
        />
      </Match>
      <Match when={ready()?.length === 0}>
        <FeedNotice title={empty().title} hint={empty().hint}>
          <Show when={isFiltered()}>
            <Button
              variant="secondary"
              size="sm"
              onClick={() => feed.session().clearCategories()}
            >
              {t('feed.categoriesShowAll')}
            </Button>
          </Show>
        </FeedNotice>
      </Match>
      <Match when={ready()}>
        {(list) => (
          <>
            <Show when={posts.isStale()}>
              <FeedNotice
                compact
                title={t('feed.stale')}
                onRetry={posts.retry}
              />
            </Show>
            <div
              data-testid="feed-posts"
              class={cn(
                'flex flex-col',
                feed.session().settings.viewMode === 'cards'
                  ? 'gap-3'
                  : 'divide-y divide-edge-muted/45'
              )}
            >
              <Key each={list()} by="id">
                {(post) => (
                  <PostItem post={post()} categories={props.categories} />
                )}
              </Key>
            </div>
            <Show when={posts.hasMore()}>
              <div class="flex justify-center py-3">
                <Button
                  variant="secondary"
                  size="sm"
                  loading={posts.isLoadingMore()}
                  onClick={posts.loadMore}
                >
                  {t('feed.showMore')}
                </Button>
              </div>
            </Show>
          </>
        )}
      </Match>
    </Switch>
  );
}
