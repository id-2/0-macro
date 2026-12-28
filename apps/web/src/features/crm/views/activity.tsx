import { t } from '@app/lib/i18n';
import EmptyStateCallsGraphic from '@design/empty-state-calls.svg';
import EmptyStateDocGraphic from '@design/empty-state-doc.svg';
import EmptyStateEmailGraphic from '@design/empty-state-email.svg';
import { SYSTEM_PROPERTY_IDS } from '@property/identifiers';
import { TagSetsQueryProvider } from '@property/tags/tag-sets-context';
import { type JSX, Show } from 'solid-js';
import { ActivityControls } from '../components/activity-controls';
import { CrmListEmpty } from '../components/list-state';
import { useCrmContext } from '../context/crm-context';
import type { CrmActivityTab } from '../core/navigation';
import { ActivitySection } from './activity-section';
import { RecordItemList } from './record-item-list';

const CONTENT = {
  email: {
    get title() {
      return t('crm.salesEmail');
    },
    get searchLabel() {
      return t('crm.searchSalesEmail');
    },
    graphic: EmptyStateEmailGraphic,
    get filteredTitle() {
      return t('crmExtra.noEmailFiltered');
    },
    get emptyTitle() {
      return t('crmExtra.noEmailLinked');
    },
    get action() {
      return t('crmExtra.newEmail');
    },
    get mobileAction() {
      return t('create.emailLabel');
    },
    get mobileAriaLabel() {
      return t('mobile.newEmail');
    },
    get description() {
      return t('crmExtra.emailActivityHint');
    },
  },
  notes: {
    get title() {
      return t('crm.salesNotes');
    },
    get searchLabel() {
      return t('crm.searchSalesNotes');
    },
    graphic: EmptyStateDocGraphic,
    get filteredTitle() {
      return t('crmExtra.noNotesFiltered');
    },
    get emptyTitle() {
      return t('crmExtra.noNotesLinked');
    },
    get action() {
      return t('crmExtra.newNote');
    },
    get mobileAction() {
      return t('create.noteLabel');
    },
    get mobileAriaLabel() {
      return t('mobile.newNote');
    },
    get description() {
      return t('crmExtra.notesActivityHint');
    },
  },
  calls: {
    get title() {
      return t('crm.salesCalls');
    },
    get searchLabel() {
      return t('crm.searchSalesCalls');
    },
    graphic: EmptyStateCallsGraphic,
    get filteredTitle() {
      return t('crmExtra.noCallsFiltered');
    },
    get emptyTitle() {
      return t('crmExtra.noCalls');
    },
    get action() {
      return t('crmExtra.newCall');
    },
    get mobileAction() {
      return t('mobile.call');
    },
    get mobileAriaLabel() {
      return t('mobile.newCall');
    },
    get description() {
      return t('crmExtra.callsActivityHint');
    },
  },
};

/** Workspace activity combines normal view controls with the fixed CRM scope. */
export function CrmActivityView(props: {
  tab: CrmActivityTab;
  title?: JSX.Element;
}) {
  const crm = useCrmContext();
  return (
    <Show
      when={props.tab !== 'tasks' ? props.tab : undefined}
      keyed
      fallback={<crm.ActivityTasks title={props.title} />}
    >
      {(activity) => (
        <TagSetsQueryProvider>
          <ActivityList tab={activity} title={props.title} />
        </TagSetsQueryProvider>
      )}
    </Show>
  );
}

function ActivityList(props: {
  tab: Exclude<CrmActivityTab, 'tasks'>;
  title?: JSX.Element;
}) {
  const crm = useCrmContext();
  const [state, setState] = crm.createActivityState(props.tab);
  const filters = crm.createActivityFilters(props.tab, state, setState);
  const source = crm.createActivity(
    () => props.tab,
    () => state
  );
  const content = () => CONTENT[props.tab];
  const create = () => {
    if (props.tab === 'email') return crm.openEmailComposer();
    return crm.openCreateItem(props.tab);
  };
  return (
    <ActivitySection
      label={content().title}
      searchLabel={content().searchLabel}
      title={props.title}
      search={state.search}
      onSearchChange={(search) => setState('search', search)}
      createLabel={content().action}
      mobileCreateLabel={content().mobileAction}
      mobileCreateAriaLabel={content().mobileAriaLabel}
      onCreate={create}
      controls={
        <ActivityControls
          label={content().title}
          state={state}
          filters={filters}
          setSort={(sort) => setState('sort', sort)}
          setDirection={(direction) => setState('direction', direction)}
          setGroupBy={(groupBy) => setState('groupBy', groupBy)}
        />
      }
    >
      <RecordItemList
        source={source}
        label={content().title}
        search={state.search}
        onClearSearch={() => setState('search', '')}
        groupByDate={state.groupBy === 'date'}
        dateField={state.sort}
        referencePropertyIds={[
          SYSTEM_PROPERTY_IDS.COMPANIES,
          SYSTEM_PROPERTY_IDS.CONTACTS,
        ]}
        emptyContent={
          <Show
            when={filters.activeCount() === 0}
            fallback={
              <CrmListEmpty
                title={content().filteredTitle}
                description={t('crmExtra.clearFiltersHint')}
                action={{
                  label: t('crmExtra.clearFilters'),
                  onClick: filters.clear,
                }}
              />
            }
          >
            <CrmListEmpty
              graphic={content().graphic}
              title={content().emptyTitle}
              description={content().description}
              action={{ label: content().action, onClick: create }}
            />
          </Show>
        }
      />
    </ActivitySection>
  );
}
