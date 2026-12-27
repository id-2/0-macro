import { t } from '@app/lib/i18n';
import PencilIcon from '@icon/system/regular/pencil-simple.svg';
import ListIcon from '@icon/system/regular/rows.svg';
import CategoriesIcon from '@icon/system/regular/sliders-horizontal.svg';
import CardsIcon from '@icon/system/regular/squares-four.svg';
import SavedIcon from '@icon/system/regular/star.svg';
import { Button, Tabs } from '@ui';
import { Match, onMount, Show, Switch } from 'solid-js';
import { CategoriesPicker } from '../components/categories-picker';
import { FeedNotice } from '../components/feed-notice';
import { FeedSkeleton } from '../components/feed-skeleton';
import { FeedTabs } from '../components/feed-tabs';
import { useFeed } from '../context/feed-context';
import type { FeedViewMode } from '../core/settings';
import { createFeedCategories } from '../primitives/feed-posts';
import type { FeedSection } from '../primitives/feed-session';
import { PostComposer } from './post-composer';
import { PostList } from './post-list';

/**
 * The feed with its tabs, filters and posts, without a heading: the page and
 * the side panel each put their own above it. `surface` keeps a separate
 * scroll position for each of them.
 */
export function FeedScreen(props: { surface: 'page' | 'panel' }) {
  const feed = useFeed();
  const categories = createFeedCategories();
  let scroller: HTMLDivElement | undefined;

  const place = () => feed.session().place;
  const settings = () => feed.session().settings;
  const scrollKey = () =>
    `${props.surface}:${place().section}:${settings().tab}`;
  const restoreScroll = () => {
    if (scroller) scroller.scrollTop = feed.session().scrollOffset(scrollKey());
  };
  // Posts that are already loaded lay out in the same task as the switch.
  const show = (change: () => void) => {
    change();
    queueMicrotask(restoreScroll);
  };
  const toggleSection = (section: FeedSection) =>
    show(() =>
      feed.session().setSection(place().section === section ? 'posts' : section)
    );
  onMount(() => {
    if (!place().revealPostId) queueMicrotask(restoreScroll);
  });

  return (
    <div class="@container flex min-h-0 flex-1 flex-col">
      <div class="mx-auto flex w-full max-w-[720px] flex-wrap items-center gap-2 px-3 py-2 touch:pt-(--mobile-content-inset-top)">
        <FeedTabs
          size="sm"
          value={place().section === 'posts' ? settings().tab : undefined}
          onChange={(tab) => show(() => feed.session().setTab(tab))}
        />
        <div class="ml-auto flex items-center gap-1">
          <Button
            variant="ghost"
            size="icon-sm"
            aria-pressed={place().section === 'saved'}
            aria-label={t('feed.saved')}
            tooltip={t('feed.saved')}
            onClick={() => toggleSection('saved')}
          >
            <SavedIcon class="size-4" aria-hidden="true" />
          </Button>
          <Button
            variant="ghost"
            size="icon-sm"
            aria-pressed={place().section === 'categories'}
            aria-label={t('feed.categoriesTitle')}
            tooltip={t('feed.categoriesTitle')}
            onClick={() => toggleSection('categories')}
          >
            <CategoriesIcon class="size-4" aria-hidden="true" />
          </Button>
          <Tabs<FeedViewMode>
            iconOnly
            size="sm"
            aria-label={t('feed.viewMode')}
            options={[
              { value: 'rss', label: t('feed.viewList'), icon: ListIcon },
              { value: 'cards', label: t('feed.viewCards'), icon: CardsIcon },
            ]}
            value={settings().viewMode}
            onChange={(mode) => feed.session().setViewMode(mode)}
          />
          <Button
            variant="secondary"
            size="sm"
            aria-expanded={place().composerOpen}
            onClick={() =>
              feed.session().setComposerOpen(!place().composerOpen)
            }
          >
            <PencilIcon class="size-3.5" aria-hidden="true" />
            {t('feed.write')}
          </Button>
        </div>
      </div>
      <div
        ref={scroller}
        class="min-h-0 flex-1 overflow-y-auto"
        onScroll={(event) =>
          feed
            .session()
            .setScrollOffset(scrollKey(), event.currentTarget.scrollTop)
        }
      >
        <div class="mx-auto w-full max-w-[720px] px-3 pb-6 touch:pb-(--mobile-content-inset-bottom)">
          <Show when={place().composerOpen}>
            <PostComposer categories={categories.list()} />
          </Show>
          <Switch>
            <Match when={place().section !== 'categories'}>
              <PostList
                saved={place().section === 'saved'}
                categories={categories.list()}
              />
            </Match>
            <Match when={categories.isPending()}>
              <FeedSkeleton rows={6} />
            </Match>
            <Match when={categories.failed()}>
              <FeedNotice
                title={t('feed.categoriesFailed')}
                hint={t('feed.failedHint')}
                onRetry={categories.retry}
              />
            </Match>
            <Match when={true}>
              <CategoriesPicker
                categories={categories.list()}
                chosen={settings().categories}
                onToggle={(slug) => feed.session().toggleCategory(slug)}
                onClear={() => feed.session().clearCategories()}
              />
            </Match>
          </Switch>
        </div>
      </div>
    </div>
  );
}
