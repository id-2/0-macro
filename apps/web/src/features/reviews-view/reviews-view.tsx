import { SectionQuickBar } from '@app/components/app/section-quick-bar/SectionQuickBar';
import {
  SearchBar,
  useViewControlHotkeys,
  useViewShell,
  ViewBreadcrumbs,
  ViewShell,
  ViewSidebar,
  ViewSwitchTrigger,
} from '@app/components/view-shell';
import { CollectionPanes } from '@app/components/view-shell/CollectionPanes';
import { ListHeaderSearch } from '@app/components/view-shell/ListHeader';
import { ViewCreateMenu } from '@app/features/command/view-create-menu';
import { t } from '@app/lib/i18n';
import {
  createSearchParams,
  type SplitNavigateOptions,
  SplitRouter,
  useNavigate,
  useParams,
} from '@app/lib/split-router';
import { usePending } from '@app/observability/flow';
import {
  githubExternalUrl,
  tryOpenGithubPullRequestExternally,
} from '@app/preferences/github-pull-request-open';
import { reviewsPrRoute, reviewsSplitRoute } from '@app/routes/routes';
import { PR_ORIGIN_TOOLS } from '@block-pr/data/pr-origin';
import {
  prLinksTarget,
  usePrLinksQuery,
} from '@block-pr/queries/pr-links-query';
import { pullRequestGithubUrl } from '@block-pr/util/pr-github-url';
import { type PillTabItem, PillTabs } from '@components/app/mobile/PillTabs';
import { useSplitLayout } from '@components/app/split-layout/layout';
import type { SplitContent } from '@components/app/split-layout/layoutManager';
import { useSplitPanelOrThrow } from '@components/app/split-layout/layoutUtils';
import { SplitPanel } from '@components/app/split-panel';
import { useUserContext } from '@core/context/user';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { debouncedDependent } from '@core/util/debounce';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  type GithubPullRequestEntity,
  ListEntityMetadataQueryProvider,
} from '@entity';
import { GithubLabelPill } from '@entity/components/GithubLabelPill';
import { useGithubLinkStatusQuery } from '@queries/auth/github-link';
import { readCachedPullRequest } from '@queries/storage/pr-mention';
import { makePersisted } from '@solid-primitives/storage';
import { Button, EmptyStatePanel } from '@ui';
import { Skeleton } from '@ui/components/Skeleton';
import {
  createMemo,
  createRenderEffect,
  createSignal,
  type JSX,
  Match,
  onMount,
  Show,
  Suspense,
  Switch,
} from 'solid-js';
import { ReviewsBoard } from './components/ReviewsBoard';
import {
  activeReviewsFilterCount,
  ReviewsControls,
  ReviewsFilterDrawer,
} from './components/ReviewsControls';
import { ReviewsEmptyState } from './components/ReviewsEmptyState';
import { ReviewsFilterSummary } from './components/ReviewsFilterSummary';
import { ReviewsList } from './components/ReviewsList';
import { ReviewsSidebar } from './components/ReviewsSidebar';
import {
  getReviewsStatusTabs,
  ReviewsStatusTabs,
} from './components/ReviewsStatusTabs';
import {
  reviewsStatusTab,
  reviewsStatusTabSelection,
  showReviewsStatusTabs,
} from './core/reviews-status';
import { createGithubConnect } from './primitives/create-github-connect';
import { createReviewsListController } from './primitives/create-reviews-list-controller';
import { useReviewsFacetsQuery } from './queries/use-reviews-facets-query';
import { useReviewsMergeabilityQuery } from './queries/use-reviews-mergeability-query';
import { useReviewsQuery } from './queries/use-reviews-query';
import {
  applyReviewLinks,
  effectiveReviewsFilters,
  hasLinkFilters,
} from './reviews-filter';
import { reviewsHostedContent } from './reviews-hosted-content';
import { reviewsTabSearch, reviewsTabSearchCodec } from './reviews-tab-search';
import {
  DEFAULT_REVIEWS_FILTERS,
  REVIEWS_SCOPES,
  type ReviewsFilterId,
  type ReviewsFilterSelection,
  type ReviewsLayout,
  type ReviewsScope,
  type ReviewsSortId,
  type ReviewsStatusTabId,
  scopeMatchesViewerGithubId,
} from './reviews-types';
import { ReviewsListHeader } from './views/ReviewsListHeader';
import { ReviewsListTopBar } from './views/ReviewsListTopBar';

const reviewScopeTitle = (scope: ReviewsScope): string =>
  ({
    all: t('reviewsView.scopeAll'),
    authored: t('reviewsView.scopeAuthored'),
    assigned: t('reviewsView.scopeAssigned'),
    involving: t('reviewsView.scopeInvolving'),
    review_requests: t('reviewsView.scopeReviewRequests'),
  })[scope];
const reviewScopeTabs = (): PillTabItem<ReviewsScope>[] =>
  REVIEWS_SCOPES.map((scope) => ({
    value: scope,
    label: reviewScopeTitle(scope),
  }));
/** The board's status filter: open pull requests on their way, and merged ones. */
const BOARD_STATUSES = ['open', 'merged'];
/** How long typing pauses before the list asks the server for the search. */
const REVIEWS_SEARCH_DEBOUNCE_MS = 150;

/** The status toggle above the list, for touch layouts and a hidden sidebar. */
function ReviewsHeaderStatusTabs(props: { children: JSX.Element }) {
  const shell = useViewShell();
  return (
    <Show
      when={
        isTouchDevice() ||
        shell.breakpoints.narrow?.() ||
        shell.aside.isCollapsed()
      }
    >
      <div class="mt-3 min-w-0 overflow-x-auto">{props.children}</div>
    </Show>
  );
}

function ReviewsRoot() {
  const panel = useSplitPanelOrThrow();
  const layout = useSplitLayout();
  createRenderEffect(() =>
    panel.handle.updateMeta?.({ splitPanelLayout: 'composable' })
  );
  const navigate = useNavigate();
  const params = useParams<{ foreignEntityId?: string }>();
  const [tabSearch] = createSearchParams(reviewsTabSearch);
  const scope = (): ReviewsScope => tabSearch.tab;
  const scopeTitle = () => reviewScopeTitle(scope());
  const [search, setSearch] = createSignal('');
  // The server searches, so the list and its empty state follow the text it
  // was last asked for rather than every keystroke.
  const searchedText = debouncedDependent(
    () => search().trim(),
    REVIEWS_SEARCH_DEBOUNCE_MS
  );
  const [reviewsLayout, setReviewsLayout] = makePersisted(
    createSignal<ReviewsLayout>('list'),
    { name: 'reviews-layout' }
  );
  const boardVisible = () => reviewsLayout() === 'board' && !isTouchDevice();
  const [sort, setSort] = createSignal<ReviewsSortId>('recently_updated');
  const [filters, setFilters] = createSignal<ReviewsFilterSelection>(
    DEFAULT_REVIEWS_FILTERS
  );
  const listVisible = () => !params.foreignEntityId;
  let focusSearch: (() => void) | undefined;
  useViewControlHotkeys({
    scopeId: panel.splitHotkeyScope,
    enabled: () => panel.isPanelActive() && listVisible() && !isTouchDevice(),
    search: {
      description: t('reviewsView.searchScopeDescription'),
      run: () => {
        focusSearch?.();
        return true;
      },
    },
  });
  const githubLink = useGithubLinkStatusQuery({ enabled: listVisible });
  const viewer = useUserContext();
  const authorLogin = () =>
    githubLink.isPending ? undefined : githubLink.data?.username;
  const authorId = () =>
    githubLink.isPending ? undefined : githubLink.data?.userId;
  const activeFilters = () => {
    const effective = effectiveReviewsFilters(filters(), Boolean(authorId()));
    // The board lays pull requests out by status itself.
    return boardVisible()
      ? { ...effective, status: BOARD_STATUSES }
      : effective;
  };
  const listEnabled = () =>
    listVisible() &&
    (!scopeMatchesViewerGithubId(scope()) || Boolean(authorId()));
  const source = useReviewsQuery(
    sort,
    () => ({
      scope: scope(),
      filters: activeFilters(),
      viewerGithubUserId: authorId(),
      search: searchedText(),
    }),
    listEnabled
  );
  usePending('reviews.items', source.isLoading);
  const facets = useReviewsFacetsQuery();
  const changeFilter = (
    group: ReviewsFilterId,
    id: string,
    selected: boolean
  ) =>
    setFilters((current) => {
      const ids = current[group];
      if (selected === ids.includes(id)) return current;
      return {
        ...current,
        [group]: selected ? [...ids, id] : ids.filter((value) => value !== id),
      };
    });
  const clearFilters = () => setFilters(DEFAULT_REVIEWS_FILTERS);
  const statusTab = () => reviewsStatusTab(filters().status);
  const selectStatusTab = (status: ReviewsStatusTabId) =>
    setFilters((current) => ({
      ...current,
      status: reviewsStatusTabSelection(status),
    }));
  const statusToggle = () =>
    !boardVisible() && showReviewsStatusTabs(filters().status)
      ? { value: statusTab(), onChange: selectStatusTab }
      : undefined;
  const clearSearch = () => setSearch('');
  const searchForTab = (tab: ReviewsScope) => ({
    [reviewsTabSearch.namespace]: reviewsTabSearchCodec.serialize({ tab }),
  });
  const openList = (options?: Pick<SplitNavigateOptions, 'replace'>) => {
    fireAndForget(
      navigate(
        { route: reviewsSplitRoute, params: {} },
        { search: searchForTab(scope()), ...options }
      ),
      'reviews-view'
    );
  };
  const selectScope = (next: ReviewsScope) =>
    navigate(
      { route: reviewsSplitRoute, params: {} },
      { search: searchForTab(next) }
    );
  const openReview = (
    foreignEntityId: string,
    newSplit: boolean,
    options?: { url?: string; forceInApp?: boolean }
  ) => {
    if (!options?.forceInApp) {
      const url =
        githubExternalUrl(options?.url) ??
        githubExternalUrl(
          source.reviews().find((review) => review.id === foreignEntityId)
            ?.metadata.url
        ) ??
        githubExternalUrl(
          pullRequestGithubUrl(
            readCachedPullRequest({ id: foreignEntityId }) ?? undefined
          )
        );
      if (tryOpenGithubPullRequestExternally(url)) {
        return;
      }
    }
    if (newSplit) {
      const tabSearchParams = reviewsTabSearchCodec.serialize({ tab: scope() });
      const content = reviewsHostedContent(
        { type: 'pr', id: foreignEntityId },
        tabSearchParams
          ? { [reviewsTabSearch.namespace]: tabSearchParams }
          : undefined
      );
      if (content)
        layout.openWithSplit(content, {
          preferNewSplit: true,
          // List and detail share the Reviews shell component identity.
          allowDuplicate: true,
        });
      return;
    }
    fireAndForget(
      navigate(
        { route: reviewsPrRoute, params: { foreignEntityId } },
        { search: searchForTab(scope()) }
      ),
      'reviews-view'
    );
  };
  const links = usePrLinksQuery(() =>
    source.reviews().map((review) => prLinksTarget(review.metadata))
  );
  const linksFor = (review: GithubPullRequestEntity) =>
    links.linksFor(prLinksTarget(review.metadata).url);
  const reviews = createMemo(() =>
    applyReviewLinks(source.reviews(), linksFor, activeFilters(), sort())
  );
  // Link filters cannot match rows before their links arrive, so an empty
  // result waits for them instead of claiming nothing matches.
  // A failed link batch can hide every row under a link filter, so the list
  // then reports it with a retry instead of an empty result.
  const linkFilterFailed = () =>
    hasLinkFilters(activeFilters()) && links.isError();
  const listSource = {
    ...source,
    isLoading: () =>
      source.isLoading() ||
      (hasLinkFilters(activeFilters()) &&
        links.isLoading() &&
        reviews().length === 0),
    error: () =>
      source.error() ??
      (linkFilterFailed() && reviews().length === 0
        ? new Error(t('reviewsView.linksLoadError'))
        : undefined),
    retry: () => {
      if (links.isError()) fireAndForget(links.retry(), 'reviews-view');
      return source.retry();
    },
  };
  const openLink = (content: SplitContent, newSplit: boolean) =>
    layout.openWithSplit(content, { preferNewSplit: newSplit });
  const listController = createReviewsListController(reviews, openReview);
  // Conflicts are read live, and only for the open pull requests on the board.
  const mergeability = useReviewsMergeabilityQuery(
    () =>
      boardVisible()
        ? source
            .reviews()
            .map((review) => review.metadata)
            .filter((pullRequest) => pullRequest.status === 'open')
        : [],
    boardVisible
  );
  const loadMore = async () => {
    if (source.isLoadingMore() || !source.hasMore()) return;
    try {
      await source.loadMore();
    } catch {
      // The query owns the page error; the board keeps its Load more button.
    }
  };
  // Tools the loaded pull requests were started from, in the filter menu's order.
  const agents = createMemo(() => {
    const found = new Set(
      source.reviews().flatMap((review) => linksFor(review)?.origin?.tool ?? [])
    );
    return PR_ORIGIN_TOOLS.filter((tool) => found.has(tool));
  });
  const selectAgents = (tools: string[]) => {
    setFilters((current) => ({ ...current, origin: tools }));
    if (!listVisible()) openList();
  };
  const selectLabels = (labels: string[]) => {
    setFilters((current) => ({ ...current, label: labels }));
    if (!listVisible()) openList();
  };
  const controls = () => ({
    sort: sort(),
    onSortChange: setSort,
    repositories: facets.repositories(),
    authors: facets.authors(),
    assignees: facets.assignees(),
    labels: facets.labels().map((label) => ({
      id: label.name,
      label: label.name,
      content: () => <GithubLabelPill name={label.name} color={label.color} />,
    })),
    hasGithubIdentity: Boolean(authorId()),
    // The board's columns are its status, so Status neither shows nor counts.
    hideStatus: boardVisible(),
    selected: boardVisible()
      ? { ...activeFilters(), status: [] }
      : activeFilters(),
    onFilterChange: changeFilter,
    onClearFilters: clearFilters,
  });
  const connectGithub = createGithubConnect();
  const githubAccountStatus = () => {
    if (githubLink.isError) return 'error' as const;
    return githubLink.isPending ? undefined : githubLink.data?.status;
  };
  const missingIdentity = () =>
    scopeMatchesViewerGithubId(scope()) && !authorId();
  // Status is the board's columns and the list's own toggle; past those, the
  // filters the viewer chose.
  const extraFilterCount = () =>
    activeReviewsFilterCount({ ...activeFilters(), status: [] }) +
    (!boardVisible() && !showReviewsStatusTabs(filters().status) ? 1 : 0);
  const nothingToShow = () => missingIdentity() || reviews().length === 0;
  const hasFilters = () =>
    boardVisible()
      ? extraFilterCount() > 0
      : activeReviewsFilterCount(activeFilters()) >
        (statusTab() === 'open' ? 1 : 0);
  /**
   * The list itself asks to connect GitHub, so the sidebar needn't. An error,
   * a page left to load, and a search or filter in a scope that isn't the
   * viewer's own say something else in its place.
   */
  const connectShown = () => {
    const status = githubAccountStatus();
    return (
      (status === 'unlinked' || status === 'reauthentication_required') &&
      !listSource.isLoading() &&
      !listSource.error() &&
      (missingIdentity() ||
        (reviews().length === 0 &&
          !source.hasMore() &&
          (scope() === 'involving' || (!searchedText() && !hasFilters()))))
    );
  };
  const emptyState = {
    onClearFilters: clearFilters,
    onClearSearch: clearSearch,
    onConnectGithub: (reconnect: boolean) =>
      fireAndForget(connectGithub(reconnect), 'reviews-view.github'),
    onRetryGithub: () => fireAndForget(githubLink.refetch(), 'reviews-view'),
  };
  const clearAll = () => {
    clearFilters();
    clearSearch();
  };
  let summary: HTMLDivElement | undefined;
  // A card promises one view, so filters left from before don't narrow it, and
  // focus lands on the line that names what shows now.
  const openQuickView = async (next: ReviewsScope) => {
    clearAll();
    await selectScope(next);
    summary?.focus();
  };
  const list = () => (
    <>
      <Show
        when={isTouchDevice()}
        fallback={
          <ReviewsListHeader
            scope={
              <ViewBreadcrumbs.Outlet
                aria-label={t('reviewsView.reviewLocation')}
              />
            }
            status={statusToggle()}
          >
            <ReviewsControls
              {...controls()}
              layout={reviewsLayout()}
              onLayoutChange={setReviewsLayout}
            />
            <ViewCreateMenu presentation="toolbar" />
            <ListHeaderSearch
              label={t('reviewsView.searchReviews')}
              value={search()}
              onValueChange={setSearch}
              focusResults={() => panel.panelRef()?.focus()}
              registerFocus={(focus) => (focusSearch = focus)}
            />
          </ReviewsListHeader>
        }
      >
        <ReviewsListTopBar />
        <ViewShell.Header>
          <div class="flex min-w-0 flex-col gap-3">
            <div class="flex h-10 min-w-0 flex-1 items-center gap-2">
              <PillTabs
                scrollable
                leading={
                  <ViewSidebar.Toggle action="expand" presentation="pill" />
                }
                items={reviewScopeTabs()}
                value={scope()}
                onChange={selectScope}
              />
              <ReviewsFilterDrawer {...controls()} />
            </div>
            <SearchBar
              label={t('reviewsView.searchReviews')}
              value={search()}
              onValueChange={setSearch}
              placeholder={t('reviewsView.searchReviews')}
            />
          </div>
          {/* The sidebar holds the toggle; without one it sits above the list. */}
          <Show when={statusToggle()}>
            {(status) => (
              <ReviewsHeaderStatusTabs>
                <ReviewsStatusTabs
                  value={status().value}
                  onChange={status().onChange}
                  class="h-auto max-w-sm"
                />
              </ReviewsHeaderStatusTabs>
            )}
          </Show>
        </ViewShell.Header>
      </Show>
      <ViewShell.Content class="flex flex-col">
        <SectionQuickBar
          sectionId="reviews"
          class="shrink-0"
          actions={{
            'filter-pending': () =>
              fireAndForget(openQuickView('review_requests'), 'reviews-view'),
            'filter-mine': () =>
              fireAndForget(openQuickView('authored'), 'reviews-view'),
          }}
        />
        <ReviewsFilterSummary
          ref={(element) => (summary = element)}
          scope={scopeTitle()}
          status={
            boardVisible()
              ? t('reviewsView.summaryBoardStatus')
              : statusToggle() && statusTab() !== 'all'
                ? getReviewsStatusTabs().find(
                    (tab) => tab.value === statusTab()
                  )?.label
                : undefined
          }
          filterCount={extraFilterCount()}
          search={search()}
          onClear={clearAll}
        />
        <Show
          when={boardVisible()}
          fallback={
            <ReviewsList
              list={listController}
              source={listSource}
              links={{
                linksFor,
                companyName: links.companyName,
                onOpen: openLink,
              }}
              scope={scope()}
              sort={sort()}
              authorLogin={authorLogin()}
              authorId={authorId()}
              viewerName={viewer.userInfo()?.name ?? undefined}
              githubIdentityLoading={githubLink.isPending}
              githubAccountStatus={githubAccountStatus()}
              search={searchedText()}
              fillViewport={hasLinkFilters(activeFilters())}
              hasFilters={hasFilters()}
              {...emptyState}
              onOpen={openReview}
            />
          }
        >
          <Switch>
            <Match
              when={
                listSource.isLoading() ||
                (missingIdentity() && githubLink.isPending)
              }
            >
              <Skeleton.Board
                label={t('reviewsView.loadingPullRequests')}
                class="size-full"
              />
            </Match>
            <Match when={listSource.error()}>
              <div
                role="alert"
                class="flex size-full flex-col items-center justify-center gap-3 text-sm text-ink-muted"
              >
                <span>{t('reviewsView.reviewsLoadError')}</span>
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() =>
                    fireAndForget(listSource.retry(), 'reviews-view')
                  }
                >
                  {t('reviewsView.tryAgain')}
                </Button>
              </div>
            </Match>
            <Match
              when={nothingToShow() && !missingIdentity() && source.hasMore()}
            >
              <EmptyStatePanel
                centered
                title={t('reviewsView.boardNoneLoaded')}
                description={
                  source.pageError()
                    ? t('reviewsView.boardLoadMoreError')
                    : t('reviewsView.boardNoneLoadedDescription')
                }
                primaryAction={{
                  label: source.isLoadingMore()
                    ? t('reviewsView.searchingMorePullRequests')
                    : t('reviewsView.loadMorePullRequests'),
                  onClick: () => fireAndForget(loadMore(), 'reviews-view'),
                }}
              />
            </Match>
            <Match when={nothingToShow()}>
              <ReviewsEmptyState
                scope={scope()}
                search={search()}
                hasFilters={hasFilters()}
                hasAuthorIdentity={Boolean(authorId())}
                githubAccountStatus={githubAccountStatus()}
                {...emptyState}
              />
            </Match>
            <Match when={true}>
              <ReviewsBoard
                reviews={reviews()}
                mergeability={mergeability.mergeability}
                links={{
                  linksFor,
                  companyName: links.companyName,
                  onOpen: openLink,
                }}
                scope={JSON.stringify([
                  scope(),
                  activeFilters(),
                  searchedText(),
                ])}
                hasMore={source.hasMore()}
                isLoadingMore={source.isLoadingMore()}
                loadMoreFailed={Boolean(source.pageError())}
                onLoadMore={() => fireAndForget(loadMore(), 'reviews-view')}
                onOpen={openReview}
              />
            </Match>
          </Switch>
        </Show>
      </ViewShell.Content>
    </>
  );

  onMount(() => panel.handle.setDisplayName(t('reviewsView.reviewsTitle')));
  return (
    <ViewBreadcrumbs.Root
      value={
        params.foreignEntityId ? `pr:${params.foreignEntityId}` : 'reviews-view'
      }
      onChange={(next) => {
        if (next === 'reviews-view') openList();
      }}
    >
      <ViewBreadcrumbs.Item
        value="reviews-view"
        order={0}
        metadata={{ type: 'reviews' }}
      >
        {(item) => {
          const button = () => (
            <ViewBreadcrumbs.ReturnButton
              isActive={item.isActive()}
              onClick={item.onSelect}
              tooltip={scopeTitle()}
            >
              {scopeTitle()}
            </ViewBreadcrumbs.ReturnButton>
          );
          // At the list itself the name switches views; deeper, it returns here.
          return (
            <Show when={item.isActive()} fallback={button()}>
              <ViewSwitchTrigger fallback={button()}>
                {scopeTitle()}
              </ViewSwitchTrigger>
            </Show>
          );
        }}
      </ViewBreadcrumbs.Item>
      <SplitPanel.Root>
        <SplitPanel.Body>
          <ViewShell.Root
            contentLayout="collection"
            asidePreferenceKey="reviews"
            resizable
            aside={{ preserveDuringResize: false }}
            main={{ preferredWidth: 640 }}
          >
            <ViewShell.Aside>
              <ReviewsSidebar
                status={statusToggle()}
                search={search()}
                onSearchChange={setSearch}
                scope={scope()}
                onScopeChange={selectScope}
                labels={facets.labels()}
                activeLabels={filters().label}
                onActiveLabelsChange={selectLabels}
                agents={agents()}
                activeAgents={filters().origin}
                onActiveAgentsChange={selectAgents}
                onOpenReview={openReview}
                activeForeignEntityId={params.foreignEntityId}
                connectShown={listVisible() && connectShown()}
              />
            </ViewShell.Aside>
            <CollectionPanes
              hasDetail={!!params.foreignEntityId}
              list={list()}
              onBack={() => openList({ replace: true })}
              returnToList={() => openList({ replace: true })}
            >
              <Suspense
                fallback={
                  <Skeleton.List
                    label={t('reviewsView.loadingReviews')}
                    variant="entity"
                    class="size-full px-2"
                  />
                }
              >
                <SplitRouter.Outlet />
              </Suspense>
            </CollectionPanes>
          </ViewShell.Root>
        </SplitPanel.Body>
      </SplitPanel.Root>
    </ViewBreadcrumbs.Root>
  );
}

export function ReviewsView() {
  return (
    <ListEntityMetadataQueryProvider>
      <ReviewsRoot />
    </ListEntityMetadataQueryProvider>
  );
}
