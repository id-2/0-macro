import { t } from '@app/lib/i18n';
import type { FeedPost } from '@queries/rox-feed/rox-feed';
import { Key } from '@solid-primitives/keyed';
import { Match, Switch } from 'solid-js';
import { FeedNotice } from './components/feed-notice';
import { FeedSkeleton } from './components/feed-skeleton';
import { FeedTabs } from './components/feed-tabs';
import { ViewCount } from './components/view-count';
import { useFeed, useOpenFeedPage } from './context/feed-context';
import { shortDate } from './core/format';
import { createFeedPosts } from './primitives/feed-posts';

function WidgetRow(props: { post: FeedPost; onOpen: () => void }) {
  return (
    <li>
      <button
        type="button"
        class="flex w-full flex-col gap-0.5 rounded px-1 py-1 text-left transition-colors hover:bg-hover/60"
        onClick={() => props.onOpen()}
      >
        <span class="line-clamp-2 text-[11px] text-ink">
          {props.post.title}
        </span>
        <span class="flex w-full items-center gap-1.5 text-[10px] text-ink-extra-muted">
          <span class="min-w-0 truncate">{props.post.sourceName}</span>
          <span aria-hidden="true">·</span>
          <time class="shrink-0" datetime={props.post.publishedAt}>
            {shortDate(props.post.publishedAt)}
          </time>
          <span class="ml-auto">
            <ViewCount count={props.post.viewsCount} />
          </span>
        </span>
      </button>
    </li>
  );
}

function WidgetPosts(props: { limit: number; onOpenFeed: () => void }) {
  const feed = useFeed();
  const posts = createFeedPosts(() => false);
  const ready = () => {
    const state = posts.state();
    return state.t === 'ready' ? state.posts.slice(0, props.limit) : undefined;
  };
  return (
    <div class="flex h-full min-h-0 flex-col gap-2">
      <FeedTabs
        size="xs"
        value={feed.session().settings.tab}
        onChange={(tab) => feed.session().setTab(tab)}
      />
      <div class="min-h-0 flex-1 overflow-y-auto">
        <Switch>
          <Match when={posts.state().t === 'loading'}>
            <FeedSkeleton rows={3} />
          </Match>
          <Match when={posts.state().t === 'error'}>
            <FeedNotice
              compact
              title={t('feed.failed')}
              onRetry={posts.retry}
            />
          </Match>
          <Match when={ready()?.length === 0}>
            <FeedNotice
              compact
              title={
                feed.session().settings.categories.length > 0
                  ? t('feed.noneFiltered')
                  : t('feed.none')
              }
            />
          </Match>
          <Match when={ready()}>
            {(list) => (
              <ul class="divide-y divide-edge-muted/45">
                <Key each={list()} by="id">
                  {(post) => (
                    <WidgetRow
                      post={post()}
                      onOpen={() => {
                        feed.session().revealPost(post().id);
                        props.onOpenFeed();
                      }}
                    />
                  )}
                </Key>
              </ul>
            )}
          </Match>
        </Switch>
      </div>
    </div>
  );
}

function SelfOpeningWidget(props: { limit: number }) {
  return <WidgetPosts limit={props.limit} onOpenFeed={useOpenFeedPage()} />;
}

/**
 * The latest posts for a home widget: the content only, since Home draws the
 * frame and the title. A row opens that post in the feed.
 */
export function FeedWidget(props: { limit?: number; onOpenFeed?: () => void }) {
  const limit = () => props.limit ?? 5;
  return (
    <Switch fallback={<SelfOpeningWidget limit={limit()} />}>
      <Match when={props.onOpenFeed}>
        {(open) => <WidgetPosts limit={limit()} onOpenFeed={() => open()()} />}
      </Match>
    </Switch>
  );
}
