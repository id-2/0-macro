import { useViewTabHotkeys, ViewSidebar } from '@app/components/view-shell';
import { SoupSectionHeader } from '@app/features/next-soup/soup-view/section-header';
import { t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { SplitHeaderLeft } from '@components/app/split-layout/components/SplitHeader';
import {
  splitRootScope,
  useSplitPanel,
} from '@components/app/split-layout/layoutUtils';
import { StaticMarkdownContext } from '@core/component/LexicalMarkdown/component/core/StaticMarkdown';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { createElementSize } from '@solid-primitives/resize-observer';
import { Button, Skeleton } from '@ui';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  type JSX,
  on,
  onCleanup,
  Show,
  Suspense,
} from 'solid-js';
import { match } from 'ts-pattern';
import { Virtualizer, type VirtualizerHandle } from 'virtua/solid';
import { ActionGraph } from '../components/action-graph';
import { ActivityFeedSkeleton } from '../components/activity-feed-skeleton';
import {
  ActivityScopePills,
  ActivityScopeTabs,
  SCOPE_TABS,
} from '../components/activity-scope-tabs';
import { ActivityTimelineRow as ActivityTimelineRowView } from '../components/activity-timeline-row';
import { TopEntitiesSection, TopEntityChip } from '../components/top-entities';
import {
  type OpenEntityTarget,
  useActivityContext,
} from '../context/activity-context';
import { entryHead, type FeedEntry } from '../core/collapse-runs';
import { entityTypeLabel } from '../core/entity-type-label';
import type { ActivityScope, ActivityTopEntity } from '../core/event';
import {
  type FeedRow,
  pinnedDayLabel,
  type RailEnds,
  shouldFetchMore,
} from '../core/feed-rows';
import { placeholderOverview } from '../core/placeholder-overview';
import { createActorName, isViewer } from '../primitives/actor-name';
import { createEntityOpener } from '../primitives/entity-opener';
import {
  createMyActivityState,
  type MyActivityState,
} from '../primitives/my-activity';
import { createValuesBelow } from '../primitives/values-below';
import { ActivityTimelineRow } from './activity-timeline-row';

/** Pixels of rows virtua keeps mounted beyond the viewport on each side. */
const FEED_BUFFER_PX = 400;

function OverviewInset(props: { children: JSX.Element }) {
  return (
    <div class="mx-1 flex w-[calc(100%-0.5rem)] min-w-0 flex-col gap-2 pb-2">
      {props.children}
    </div>
  );
}

/** Why the feed has no rows: what is missing, what to expect, and a retry. */
function FeedStatus(props: {
  title: string;
  hint: string;
  onRetry?: () => void;
}) {
  return (
    <div
      class="mx-1 flex w-[calc(100%-0.5rem)] flex-col items-center gap-1 px-4 py-10 text-center"
      role={props.onRetry ? 'alert' : 'status'}
    >
      <p class="text-ink text-sm">{props.title}</p>
      <p class="max-w-[52ch] text-ink-muted text-sm">{props.hint}</p>
      <Show when={props.onRetry}>
        {(retry) => (
          <Button
            variant="secondary"
            size="sm"
            class="mt-2"
            onClick={() => retry()()}
          >
            {t('activity.retry')}
          </Button>
        )}
      </Show>
    </div>
  );
}

/**
 * The user's own activity or their team's, newest first, as one virtualized
 * list; the user's own feed has the overview card as its first row. The
 * host owns the selected `scope` and decides what a row click opens.
 * Scrolling near the end fetches the next page. Reads `ActivityContext`.
 *
 * Rows are absolutely positioned by the virtualizer, so a day header cannot
 * stick on its own. Instead a zero-height sticky slot at the head of the
 * scroller repeats the day header that governs the first visible row.
 *
 * On full-frame touch devices the split header floats over the content, so
 * an in-scroll spacer (measured, then handed to virtua as `startMargin`, the
 * `SoupList` pattern) rests the list and the You / Team pills below it and
 * the pinned header sticks under it; a matching spacer clears the bottom
 * toolbar.
 */
export function MyActivityView(props: {
  scope: ActivityScope;
  onScopeChange: (scope: ActivityScope) => void;
  onOpen: (target: OpenEntityTarget) => void;
}) {
  const context = useActivityContext();
  const state = createMyActivityState(context, () => props.scope);
  const [scopeTabs, setScopeTabs] = createSignal<HTMLElement>();
  const panel = useSplitPanel();
  if (panel) {
    useViewTabHotkeys<ActivityScope>({
      scopeId: splitRootScope(panel),
      enabled: panel.isPanelActive,
      tabs: scopeTabs,
      ids: () => SCOPE_TABS.map((tab) => tab.value),
      activeId: () => props.scope,
      setActiveId: props.onScopeChange,
      label: (scope) =>
        SCOPE_TABS.find((tab) => tab.value === scope)?.label ?? scope,
    });
  }
  usePending('activity.feed', () => state.feed().t === 'loading');
  usePending(
    'activity.overview',
    () => props.scope !== 'team' && state.overview().t === 'loading'
  );
  const [scroller, setScroller] = createSignal<HTMLDivElement>();
  const [topSpacer, setTopSpacer] = createSignal<HTMLDivElement>();
  const topSpacerSize = createElementSize(topSpacer);
  const [list, setList] = createSignal<HTMLDivElement>();
  const valuesBelow = createValuesBelow(list);
  const [startIndex, setStartIndex] = createSignal(0);
  const [scrollOffset, setScrollOffset] = createSignal(0);
  let handle: VirtualizerHandle | undefined;

  // Until the list itself reaches the top edge its first day header is in
  // view, so nothing pins (the team feed has no overview row above it, and
  // on touch the You / Team pills sit where the pinned copy would).
  const pinnedDay = createMemo(() =>
    scrollOffset() > (topSpacerSize.height ?? 0)
      ? pinnedDayLabel(state.rows(), startIndex())
      : undefined
  );

  const fetchMoreIfNearEnd = (offset: number) => {
    if (!handle) return;
    if (
      shouldFetchMore({
        scrollSize: handle.scrollSize,
        viewportSize: handle.viewportSize,
        offset,
      })
    ) {
      state.loadMore();
    }
  };

  const onScroll = (offset: number) => {
    setScrollOffset(offset);
    if (handle) setStartIndex(handle.findItemIndex(offset));
    fetchMoreIfNearEnd(offset);
  };

  // The other tab's rows replace these wholesale, so its feed opens at the top.
  createEffect(
    on(
      () => props.scope,
      () => handle?.scrollTo(0),
      { defer: true }
    )
  );

  // A page that does not fill the viewport never scrolls, so re-check once
  // virtua has laid out the new rows.
  createEffect(
    on(state.rows, () => {
      const frame = requestAnimationFrame(() =>
        fetchMoreIfNearEnd(handle?.scrollOffset ?? 0)
      );
      onCleanup(() => cancelAnimationFrame(frame));
    })
  );

  return (
    <div class="@container/u-list flex size-full flex-col">
      <SplitHeaderLeft>
        <div class="flex items-center gap-3">
          <ViewSidebar.Title caret={false}>
            {t('activity.title')}
          </ViewSidebar.Title>
          <Show when={!isTouchDevice()}>
            <ActivityScopeTabs
              ref={setScopeTabs}
              value={props.scope}
              onChange={props.onScopeChange}
            />
          </Show>
        </div>
      </SplitHeaderLeft>
      <StaticMarkdownContext>
        <div ref={setScroller} class="min-h-0 flex-1 overflow-y-auto py-1">
          <div class="pointer-events-none sticky top-0 z-10 mx-auto h-0 w-full max-w-[1000px] touch:top-(--mobile-content-inset-top)">
            <Show when={pinnedDay()}>
              {(label) => (
                <div class="pt-1" data-activity-pinned-day>
                  <SoupSectionHeader>{label()}</SoupSectionHeader>
                </div>
              )}
            </Show>
          </div>
          <div ref={setTopSpacer} class="touch:pt-(--mobile-content-inset-top)">
            <Show when={isTouchDevice()}>
              <div class="px-(--mobile-chrome-gutter) pb-2">
                <ActivityScopePills
                  value={props.scope}
                  onChange={props.onScopeChange}
                />
              </div>
            </Show>
          </div>
          <div ref={setList} class="mx-auto w-full max-w-[1000px]">
            <Virtualizer
              data={state.rows()}
              scrollRef={scroller()}
              ref={(next) => {
                handle = next;
              }}
              startMargin={topSpacerSize.height ?? 0}
              bufferSize={FEED_BUFFER_PX}
              onScroll={onScroll}
            >
              {(row) => (
                <FeedRowView
                  row={row}
                  state={state}
                  scope={props.scope}
                  valuesBelow={valuesBelow()}
                  onOpen={props.onOpen}
                />
              )}
            </Virtualizer>
          </div>
          <div
            aria-hidden
            class="h-0 touch:h-(--mobile-content-inset-bottom)"
          />
        </div>
      </StaticMarkdownContext>
    </div>
  );
}

function FeedRowView(props: {
  row: FeedRow;
  state: MyActivityState;
  scope: ActivityScope;
  valuesBelow: boolean;
  onOpen: (target: OpenEntityTarget) => void;
}) {
  return match(props.row)
    .with({ kind: 'overview' }, () => (
      <OverviewRow state={props.state} onOpen={props.onOpen} />
    ))
    .with({ kind: 'day' }, (row) => (
      <SoupSectionHeader>{row.label}</SoupSectionHeader>
    ))
    .with({ kind: 'entry' }, (row) => (
      <NamedActivityRow
        entry={row.entry}
        rail={row.rail}
        valuesBelow={props.valuesBelow}
        onOpen={props.onOpen}
      />
    ))
    .with({ kind: 'status', status: 'loading' }, () => (
      <ActivityFeedSkeleton label={t('activity.loading')} count={6} />
    ))
    .with({ kind: 'status', status: 'error' }, () => (
      <FeedStatus
        title={t('activity.feedError')}
        hint={t('activity.feedErrorHint')}
        onRetry={props.state.retryFeed}
      />
    ))
    .with({ kind: 'status', status: 'empty' }, () => (
      <FeedStatus
        title={
          props.scope === 'team'
            ? t('activity.emptyTeam')
            : t('activity.emptyMine')
        }
        hint={
          props.scope === 'team'
            ? t('activity.emptyTeamHint')
            : t('activity.emptyMineHint')
        }
      />
    ))
    .with({ kind: 'tail' }, () => <FeedTail state={props.state} />)
    .exhaustive();
}

function FeedTail(props: { state: MyActivityState }) {
  const ready = () => {
    const feed = props.state.feed();
    return feed.t === 'ready' ? feed : undefined;
  };
  return (
    <div
      class="flex min-h-10 items-center justify-center gap-2 text-ink-muted text-sm"
      aria-live="polite"
      data-activity-feed-tail
    >
      <Show when={ready()?.loadingMore}>
        <ActivityFeedSkeleton label={t('activity.loadingMore')} count={1} />
      </Show>
      <Show when={!ready()?.loadingMore && ready()?.moreFailed}>
        <span>{t('activity.loadMoreFailed')}</span>
        <button
          type="button"
          class="text-ink underline-offset-2 hover:underline"
          onClick={() => props.state.retryMore()}
        >
          {t('activity.retry')}
        </button>
      </Show>
    </div>
  );
}

function OverviewRow(props: {
  state: MyActivityState;
  onOpen: (target: OpenEntityTarget) => void;
}) {
  const overview = () => {
    const current = props.state.overview();
    return current.t === 'ready' ? current.overview : undefined;
  };
  return (
    <Show
      when={overview()}
      fallback={
        <OverviewInset>
          <Show
            when={props.state.overview().t === 'error'}
            fallback={
              <ActionGraph
                overview={placeholderOverview(new Date())}
                skeleton
              />
            }
          >
            <div
              class="flex flex-wrap items-center gap-2 px-2 py-1 text-ink-muted text-xs"
              role="alert"
            >
              <span>{t('activity.overviewError')}</span>
              <Button
                variant="secondary"
                size="xs"
                onClick={() => props.state.retryOverview()}
              >
                {t('activity.retry')}
              </Button>
            </div>
          </Show>
        </OverviewInset>
      }
    >
      {(overview) => (
        <OverviewInset>
          <ActionGraph overview={overview()} />
          <Show when={overview().topEntities.length > 0}>
            <TopEntitiesSection>
              <For each={overview().topEntities}>
                {(entity) => (
                  <OpenableTopEntityChip
                    entity={entity}
                    onOpen={props.onOpen}
                  />
                )}
              </For>
            </TopEntitiesSection>
          </Show>
        </OverviewInset>
      )}
    </Show>
  );
}

// Rows mount as the user scrolls, and a row whose entity preview is still a
// cold query suspends the nearest boundary. Each row carries its own so the
// pane boundary never re-inserts the scroller, which would reset its scroll
// position to the top.
function NamedActivityRow(props: {
  entry: FeedEntry;
  rail: RailEnds;
  valuesBelow: boolean;
  onOpen: (target: OpenEntityTarget) => void;
}) {
  const context = useActivityContext();
  const name = createActorName(context, () => entryHead(props.entry).actorId);
  return (
    <Suspense
      fallback={
        <ActivityTimelineRowView
          entry={props.entry}
          actorName={name()}
          viewer={isViewer(context, entryHead(props.entry).actorId)}
          rail={props.rail}
          typeLabel={entityTypeLabel(entryHead(props.entry).entityType)}
        />
      }
    >
      <ActivityTimelineRow
        entry={props.entry}
        actorName={name()}
        rail={props.rail}
        valuesBelow={props.valuesBelow}
        onOpen={props.onOpen}
      />
    </Suspense>
  );
}

function OpenableTopEntityChip(props: {
  entity: ActivityTopEntity;
  onOpen: (target: OpenEntityTarget) => void;
}) {
  return (
    <Suspense
      fallback={
        <Skeleton.Root label={t('activity.loadingItem')} class="inline-flex">
          <Skeleton.Box radius="full" class="h-[26px] w-28" />
        </Skeleton.Root>
      }
    >
      <ResolvedTopEntityChip entity={props.entity} onOpen={props.onOpen} />
    </Suspense>
  );
}

function ResolvedTopEntityChip(props: {
  entity: ActivityTopEntity;
  onOpen: (target: OpenEntityTarget) => void;
}) {
  const context = useActivityContext();
  const opener = createEntityOpener(
    context,
    () => props.entity.entityId,
    () => props.entity.entityType,
    props.onOpen
  );
  const handlers = () => {
    const current = opener();
    const target =
      current?.display.blockOrFileType() ||
      current?.display.nativeProjectId?.();
    return target ? current?.handlers : undefined;
  };
  return (
    <TopEntityChip
      entity={props.entity}
      display={opener()?.display}
      onMouseDown={handlers()?.onMouseDown}
      onOpen={handlers()?.onClick}
    />
  );
}
