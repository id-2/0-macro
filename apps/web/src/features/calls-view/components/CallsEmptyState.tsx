import { DOCS_BASE } from '@app/constants/docs-links';
import { type TranslationKey, t } from '@app/lib/i18n';
import EmptyStateCallsGraphic from '@design/empty-state-calls.svg';
import EmptyStateNoFilterMatchGraphic from '@design/empty-state-no-filter-match.svg';
import EmptyStateNoSearchMatchGraphic from '@design/empty-state-no-search-match.svg';
import { EmptyStatePanel } from '@ui';
import { Match, Switch } from 'solid-js';

type EmptyCopy = {
  title: TranslationKey;
  description: TranslationKey;
  filteredTitle: TranslationKey;
};

const ALL_COPY: EmptyCopy = {
  title: 'callsView.emptyTitle',
  description: 'callsView.emptyDescription',
  filteredTitle: 'callsView.emptyFilteredTitle',
};

const TAB_COPY: Partial<Record<string, EmptyCopy>> = {
  missed: {
    title: 'callsView.emptyMissedTitle',
    description: 'callsView.emptyMissedDescription',
    filteredTitle: 'callsView.emptyFilteredMissedTitle',
  },
  unattended: {
    title: 'callsView.emptyUnattendedTitle',
    description: 'callsView.emptyUnattendedDescription',
    filteredTitle: 'callsView.emptyFilteredUnattendedTitle',
  },
};

/**
 * Why the Calls list is empty: the category itself has none, or a search or
 * extra filters hide them. Each case offers the way back that fits it.
 */
export function CallsEmptyState(props: {
  tab: string | undefined;
  query: string;
  filtered: boolean;
  /** Names of the filters on top of the tab, when they are known. */
  filterNames: string[];
  onClearFilters: () => void;
  onClearSearch: () => void;
  onShowAll: () => void;
}) {
  const tabCopy = () => (props.tab ? TAB_COPY[props.tab] : undefined);
  const copy = () => tabCopy() ?? ALL_COPY;
  const showAll = () =>
    tabCopy()
      ? { label: t('callsView.showAll'), onClick: () => props.onShowAll() }
      : undefined;
  return (
    <Switch>
      <Match when={props.query.trim()}>
        {(query) => (
          <EmptyStatePanel
            centered
            graphic={EmptyStateNoSearchMatchGraphic}
            title={t('callsView.emptySearchTitle', { query: query() })}
            description={t('callsView.emptySearchDescription')}
            primaryAction={{
              label: t('callsView.clearSearch'),
              onClick: () => props.onClearSearch(),
            }}
            secondaryAction={
              props.filtered
                ? {
                    label: t('callsView.clearFilters'),
                    onClick: () => props.onClearFilters(),
                  }
                : showAll()
            }
          />
        )}
      </Match>
      <Match when={props.filtered}>
        <EmptyStatePanel
          centered
          graphic={EmptyStateNoFilterMatchGraphic}
          title={t(copy().filteredTitle)}
          description={
            props.filterNames.length > 0
              ? t('callsView.emptyFilteredBy', {
                  filters: props.filterNames.join(', '),
                })
              : t('callsView.emptyFilteredDescription')
          }
          primaryAction={{
            label: t('callsView.clearFilters'),
            onClick: () => props.onClearFilters(),
          }}
          secondaryAction={showAll()}
        />
      </Match>
      <Match when={true}>
        <EmptyStatePanel
          centered
          graphic={EmptyStateCallsGraphic}
          title={t(copy().title)}
          description={t(copy().description)}
          primaryAction={showAll()}
          documentationUrl={
            tabCopy() ? undefined : `${DOCS_BASE}/product/calls`
          }
        />
      </Match>
    </Switch>
  );
}
