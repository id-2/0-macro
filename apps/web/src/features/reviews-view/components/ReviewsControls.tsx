import {
  type ListControlOption,
  ListFilterDropdown,
  type ListFilterGroup,
  ListSortDropdown,
  MobileFilterDrawer,
  useViewControlHotkeys,
} from '@app/components/view-shell';
import { t } from '@app/lib/i18n';
import { PrOriginIcon, PrPriorityIcon } from '@block-pr/component/PrLinks';
import {
  PR_PRIORITY_IDS,
  type PrLinkKind,
  type PrPriorityId,
} from '@block-pr/data/pr-links';
import { PR_ORIGIN_LABELS, PR_ORIGIN_TOOLS } from '@block-pr/data/pr-origin';
import { HeaderActionGroup } from '@components/app/HeaderActionGroup';
import { MobileDrawer } from '@components/app/mobile/MobileDrawer';
import { useSplitPanelOrThrow } from '@components/app/split-layout/layoutUtils';
import BoardIcon from '@icon/system/regular/kanban.svg';
import ListIcon from '@icon/system/regular/list-bullets.svg';
import { Accordion } from '@kobalte/core/accordion';
import { ButtonGroup } from '@ui';
import { createSignal, For } from 'solid-js';
import { UNKNOWN_ORIGIN } from '../reviews-filter';
import type {
  ReviewsFilterId,
  ReviewsFilterSelection,
  ReviewsLayout,
  ReviewsReviewFilterId,
  ReviewsSortId,
  ReviewsStatusFilterId,
} from '../reviews-types';

export type ReviewsControlProps = {
  sort: ReviewsSortId;
  onSortChange: (sort: ReviewsSortId) => void;
  repositories: ListControlOption<string>[];
  authors: ListControlOption<string>[];
  assignees: ListControlOption<string>[];
  labels: ListControlOption<string>[];
  /** Offers the review filters that match the viewer's GitHub user id. */
  hasGithubIdentity: boolean;
  /** Leaves out Status, for layouts that lay pull requests out by status. */
  hideStatus?: boolean;
  selected: ReviewsFilterSelection;
  onFilterChange: (
    group: ReviewsFilterId,
    id: string,
    selected: boolean
  ) => void;
  onClearFilters: () => void;
};

const SORT_OPTIONS: ListControlOption<ReviewsSortId>[] = [
  {
    id: 'priority',
    get label() {
      return t('reviewsView.sortPriority');
    },
  },
  {
    id: 'recently_updated',
    get label() {
      return t('reviewsView.sortRecentlyUpdated');
    },
  },
  {
    id: 'least_recently_updated',
    get label() {
      return t('reviewsView.sortLeastRecentlyUpdated');
    },
  },
  {
    id: 'newest',
    get label() {
      return t('reviewsView.sortNewest');
    },
  },
  {
    id: 'oldest',
    get label() {
      return t('reviewsView.sortOldest');
    },
  },
];

const STATUS_OPTIONS: ListControlOption<ReviewsStatusFilterId>[] = [
  {
    id: 'open',
    get label() {
      return t('reviewsView.filterOpen');
    },
  },
  {
    id: 'closed',
    get label() {
      return t('reviewsView.filterClosed');
    },
  },
  {
    id: 'merged',
    get label() {
      return t('reviewsView.filterMerged');
    },
  },
];

const REVIEW_OPTIONS: ListControlOption<ReviewsReviewFilterId>[] = [
  {
    id: 'reviewed_by_me',
    get label() {
      return t('reviewsView.reviewedByYou');
    },
  },
  {
    id: 'not_reviewed_by_me',
    get label() {
      return t('reviewsView.notReviewedByYou');
    },
  },
  {
    id: 'awaiting_my_review',
    get label() {
      return t('reviewsView.awaitingYourReview');
    },
  },
];

const PRIORITY_LABELS: Record<PrPriorityId, string> = {
  get urgent() {
    return t('reviewsView.priorityUrgent');
  },
  get high() {
    return t('reviewsView.priorityHigh');
  },
  get medium() {
    return t('reviewsView.priorityMedium');
  },
  get low() {
    return t('reviewsView.priorityLow');
  },
  get none() {
    return t('reviewsView.priorityNone');
  },
};

const PRIORITY_OPTIONS: ListControlOption<string>[] = PR_PRIORITY_IDS.map(
  (id) => ({
    id,
    get label() {
      return PRIORITY_LABELS[id];
    },
    icon: () => <PrPriorityIcon priority={id} />,
  })
);

const ORIGIN_OPTIONS: ListControlOption<string>[] = [
  ...PR_ORIGIN_TOOLS.map((tool) => ({
    id: tool,
    get label() {
      return PR_ORIGIN_LABELS[tool];
    },
    icon: () => <PrOriginIcon tool={tool} class="size-4" />,
  })),
  {
    id: UNKNOWN_ORIGIN,
    get label() {
      return t('reviewsView.unknown');
    },
  },
];

const LINKED_OPTIONS: ListControlOption<string>[] = [
  {
    id: 'agent',
    get label() {
      return t('reviewsView.linkedAgentSession');
    },
  },
  {
    id: 'ticket',
    get label() {
      return t('reviewsView.linkedTicket');
    },
  },
  {
    id: 'customer',
    get label() {
      return t('reviewsView.linkedCustomer');
    },
  },
  {
    id: 'channel',
    get label() {
      return t('reviewsView.linkedChannel');
    },
  },
] satisfies ListControlOption<PrLinkKind>[];

function filterGroups(
  props: ReviewsControlProps
): ListFilterGroup<ReviewsFilterId, string>[] {
  return [
    ...(props.hideStatus
      ? []
      : [
          {
            id: 'status' as const,
            get label() {
              return t('reviewsView.filterStatus');
            },
            options: STATUS_OPTIONS,
          },
        ]),
    {
      id: 'priority',
      get label() {
        return t('reviewsView.filterPriority');
      },
      options: PRIORITY_OPTIONS,
    },
    {
      id: 'linked',
      get label() {
        return t('reviewsView.linkedTo');
      },
      options: LINKED_OPTIONS,
    },
    {
      id: 'origin',
      get label() {
        return t('reviewsView.startedFrom');
      },
      options: ORIGIN_OPTIONS,
    },
    {
      id: 'repository',
      get label() {
        return t('reviewsView.filterRepository');
      },
      options: props.repositories,
      get searchPlaceholder() {
        return t('reviewsView.searchRepositories');
      },
    },
    {
      id: 'author',
      get label() {
        return t('reviewsView.filterAuthor');
      },
      options: props.authors,
      get searchPlaceholder() {
        return t('reviewsView.searchAuthors');
      },
    },
    {
      id: 'assignee',
      get label() {
        return t('reviewsView.filterAssignee');
      },
      options: props.assignees,
      get searchPlaceholder() {
        return t('reviewsView.searchAssignees');
      },
    },
    {
      id: 'label',
      get label() {
        return t('reviewsView.filterLabel');
      },
      options: props.labels,
      get searchPlaceholder() {
        return t('reviewsView.searchLabels');
      },
    },
    ...(props.hasGithubIdentity
      ? [
          {
            id: 'review' as const,
            get label() {
              return t('reviewsView.filterReviews');
            },
            options: REVIEW_OPTIONS,
          },
        ]
      : []),
  ];
}

function isSelected(
  props: ReviewsControlProps,
  group: ReviewsFilterId,
  id: string
) {
  return props.selected[group].includes(id);
}

export const activeReviewsFilterCount = (selected: ReviewsFilterSelection) =>
  Object.values(selected).reduce((count, ids) => count + ids.length, 0);

export function ReviewsControls(
  props: ReviewsControlProps & {
    layout: ReviewsLayout;
    onLayoutChange: (layout: ReviewsLayout) => void;
  }
) {
  const panel = useSplitPanelOrThrow();
  const [openMenu, setOpenMenu] = createSignal<'filters' | 'sort'>();
  let filterTrigger: HTMLButtonElement | undefined;
  let sortTrigger: HTMLButtonElement | undefined;

  const handleMenuOpenChange =
    (menu: 'filters' | 'sort') => (open: boolean) => {
      setOpenMenu((current) =>
        open ? menu : current === menu ? undefined : current
      );
    };

  useViewControlHotkeys({
    scopeId: panel.splitHotkeyScope,
    enabled: panel.isPanelActive,
    filter: {
      description: t('reviewsView.filterPullRequests'),
      run: () => {
        if (!filterTrigger) return false;
        setOpenMenu('filters');
        return true;
      },
    },
    sort: {
      description: t('reviewsView.sortPullRequests'),
      run: () => {
        if (!sortTrigger) return false;
        setOpenMenu('sort');
        return true;
      },
    },
  });

  const activeCount = () => activeReviewsFilterCount(props.selected);

  return (
    <>
      <HeaderActionGroup label={t('reviewsView.reviewFilters')} size="md">
        <ListFilterDropdown
          grouped
          size={activeCount() ? 'md' : 'icon-md'}
          label={t('reviewsView.filterPullRequests')}
          activeCount={activeCount()}
          groups={filterGroups(props)}
          open={openMenu() === 'filters'}
          onOpenChange={handleMenuOpenChange('filters')}
          triggerRef={(element) => (filterTrigger = element)}
          isSelected={(group, id) => isSelected(props, group, id)}
          selectedIds={(group) => props.selected[group]}
          onSelectionChange={props.onFilterChange}
          onClear={props.onClearFilters}
        />
      </HeaderActionGroup>
      <HeaderActionGroup label={t('reviewsView.reviewLayout')} size="md">
        <ButtonGroup.Button
          aria-label={t('reviewsView.listLayout')}
          tooltip={t('reviewsView.listLayout')}
          variant="ghost"
          size="icon-md"
          aria-pressed={props.layout === 'list'}
          onClick={() => props.onLayoutChange('list')}
        >
          <ListIcon class="size-4" />
        </ButtonGroup.Button>
        <ButtonGroup.Button
          aria-label={t('reviewsView.boardLayout')}
          tooltip={t('reviewsView.boardLayout')}
          variant="ghost"
          size="icon-md"
          aria-pressed={props.layout === 'board'}
          onClick={() => props.onLayoutChange('board')}
        >
          <BoardIcon class="size-4" />
        </ButtonGroup.Button>
      </HeaderActionGroup>
      <HeaderActionGroup label={t('reviewsView.reviewViewOptions')} size="md">
        <ListSortDropdown
          grouped
          size="icon-md"
          label={t('reviewsView.sortPullRequests')}
          value={props.sort}
          options={SORT_OPTIONS}
          open={openMenu() === 'sort'}
          onChange={props.onSortChange}
          onOpenChange={handleMenuOpenChange('sort')}
          triggerRef={(element) => (sortTrigger = element)}
        />
      </HeaderActionGroup>
    </>
  );
}

export function ReviewsFilterDrawer(props: ReviewsControlProps) {
  const groups = () => filterGroups(props);
  const activeCount = () => activeReviewsFilterCount(props.selected);

  return (
    <MobileFilterDrawer
      triggerLabel={t('reviewsView.openPullRequestFilters')}
      label={t('reviewsView.pullRequestListControls')}
      activeCount={activeCount()}
      onClear={props.onClearFilters}
    >
      <MobileDrawer.Label id="reviews-sort-label" class="pt-4">
        {t('reviewsView.sort')}
      </MobileDrawer.Label>
      <MobileDrawer.Section
        role="radiogroup"
        aria-labelledby="reviews-sort-label"
      >
        <For each={SORT_OPTIONS}>
          {(option) => (
            <MobileFilterDrawer.Option
              selectionMode="single"
              checked={props.sort === option.id}
              onChange={() => props.onSortChange(option.id)}
            >
              {option.label}
            </MobileFilterDrawer.Option>
          )}
        </For>
      </MobileDrawer.Section>
      <MobileDrawer.Label class="pt-4">
        {t('reviewsView.filters')}
      </MobileDrawer.Label>
      <Accordion multiple collapsible defaultValue={['priority']}>
        <div class="flex flex-col gap-3">
          <For each={groups()}>
            {(group) => (
              <MobileFilterDrawer.Section
                value={group.id}
                label={group.label}
                activeCount={
                  group.options.filter((option) =>
                    isSelected(props, group.id, option.id)
                  ).length
                }
              >
                <For each={group.options}>
                  {(option) => (
                    <MobileFilterDrawer.Option
                      checked={isSelected(props, group.id, option.id)}
                      onChange={(selected) =>
                        props.onFilterChange(group.id, option.id, selected)
                      }
                    >
                      {option.content?.() ?? option.label}
                    </MobileFilterDrawer.Option>
                  )}
                </For>
              </MobileFilterDrawer.Section>
            )}
          </For>
        </div>
      </Accordion>
    </MobileFilterDrawer>
  );
}
