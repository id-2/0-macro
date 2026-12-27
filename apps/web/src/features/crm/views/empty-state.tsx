import { useFilterRefinements } from '@app/features/next-soup/soup-view/filters-bar/use-filter-refinements';
import { t } from '@app/lib/i18n';
import EmptyStateCompaniesGraphic from '@design/empty-state-companies.svg';
import { EmptyStatePanel } from '@ui';
import { Match, Switch } from 'solid-js';
import {
  CrmListEmpty,
  CrmListError,
  CrmListSearchEmpty,
  CrmListSkeleton,
} from '../components/list-state';
import { useCrmContext } from '../context/crm-context';
import { useCrmWorkspace } from '../context/workspace-context';
import { useCurrentTeamQuery } from './use-crm';

/** Names what narrows the list, so an empty result explains itself. */
function AppliedFiltersHint() {
  const { consolidatedFiltersList } = useFilterRefinements();
  const names = () =>
    consolidatedFiltersList()
      .map((filter) => {
        const values = filter
          .values()
          .map((value) => value.label)
          .join(', ');
        return values
          ? `${filter.categoryLabel}: ${values}`
          : filter.categoryLabel;
      })
      .join('; ');
  return (
    <>
      {names()
        ? t('crmExtra.appliedFilters', { names: names() })
        : t('crmExtra.savedSelection')}{' '}
      {t('crmExtra.adjustFilters')}
    </>
  );
}

export function CrmEmptyState(
  props: {
    filtered?: boolean;
    onClearFilters?: () => void;
    onClearPeopleSearch?: () => void;
    onEditList?: () => void;
  } = {}
) {
  const {
    host,
    activeTab,
    peopleVisibility,
    queryFilters,
    searchText,
    setSearchText,
  } = useCrmWorkspace();
  const { openCreateCompany, openCreateContact, createNavigation } =
    useCrmContext();
  const navigation = createNavigation();
  const peopleSearch = () => queryFilters.state.include.crmContactSearch;
  const teamQuery = useCurrentTeamQuery();
  const teamResolved = () => teamQuery.data !== undefined;
  const hasNoTeam = () => teamQuery.data === null;
  return (
    <Switch>
      <Match when={teamQuery.isError && !teamResolved()}>
        <CrmListError
          title={t('crmExtra.settingsFailed')}
          onRetry={() => teamQuery.refetch()}
        />
      </Match>
      <Match when={!teamResolved()}>
        <CrmListSkeleton label={t('crmExtra.loadingCrm')} />
      </Match>
      <Match when={hasNoTeam()}>
        <EmptyStatePanel
          centered
          topSpacerClass="grow-[0.5] basis-0 mobile:basis-0"
          graphic={EmptyStateCompaniesGraphic}
          title={t('crmExtra.joinTeamTitle')}
          description={t('crmExtra.joinTeamHint')}
          primaryAction={{
            label: t('crmExtra.openTeamSettings'),
            onClick: () => host.openTeamSettings(),
          }}
        />
      </Match>
      <Match when={activeTab() === 'people' && !!peopleSearch()}>
        <CrmListSearchEmpty
          title={
            peopleVisibility.showRemoved()
              ? t('crmExtra.noMatchingArchivedPeople')
              : t('crmExtra.noMatchingPeople')
          }
          description={t('crmExtra.tryNameOrEmail')}
          onClearSearch={props.onClearPeopleSearch}
        />
      </Match>
      <Match when={peopleVisibility.showRemoved()}>
        <CrmListEmpty
          title={
            activeTab() === 'people'
              ? t('crmExtra.noArchivedPeople')
              : t('crmExtra.noArchivedCompanies')
          }
        />
      </Match>
      <Match when={activeTab() === 'people' && props.filtered}>
        <CrmListEmpty
          filtered
          title={t('crmExtra.noPeopleFiltered')}
          description={<AppliedFiltersHint />}
          action={
            props.onClearFilters
              ? {
                  label: t('crmExtra.clearFilters'),
                  onClick: props.onClearFilters,
                }
              : undefined
          }
        />
      </Match>
      <Match when={activeTab() === 'people'}>
        <CrmListEmpty
          title={t('crmExtra.noPeople')}
          description={
            <>
              {t('crmExtra.noPeopleHint')} {t('crmExtra.peopleVsContacts')}
            </>
          }
          secondaryAction={{
            label: t('crmExtra.openChatContacts'),
            onClick: () => navigation.showContacts(),
          }}
          action={{
            label: t('crmExtra.addPerson'),
            onClick: () => openCreateContact(),
          }}
        />
      </Match>
      <Match when={!!searchText().trim()}>
        <CrmListSearchEmpty
          title={t('crmExtra.noMatchingCompanies')}
          onClearSearch={() => setSearchText('')}
        />
      </Match>
      <Match when={props.filtered && !activeTab()?.startsWith('list:')}>
        <CrmListEmpty
          filtered
          title={t('crmExtra.noCompaniesFiltered')}
          description={<AppliedFiltersHint />}
          action={
            props.onClearFilters
              ? {
                  label: t('crmExtra.clearFilters'),
                  onClick: props.onClearFilters,
                }
              : undefined
          }
        />
      </Match>
      <Match when={true}>
        <CrmListEmpty
          title={
            !activeTab() || activeTab() === 'active'
              ? t('crmExtra.noCustomers')
              : activeTab()?.startsWith('list:')
                ? t('crmExtra.noCompaniesInList')
                : t('crmExtra.noCompaniesInView')
          }
          description={
            !activeTab() || activeTab() === 'active'
              ? t('crmExtra.noCustomersHint')
              : activeTab()?.startsWith('list:')
                ? t('crmExtra.listEmptyHint')
                : t('crmExtra.viewEmptyHint')
          }
          action={
            !activeTab() || activeTab() === 'active'
              ? { label: t('crmExtra.addCompany'), onClick: openCreateCompany }
              : props.onEditList
                ? { label: t('crmExtra.editList'), onClick: props.onEditList }
                : undefined
          }
        />
      </Match>
    </Switch>
  );
}
