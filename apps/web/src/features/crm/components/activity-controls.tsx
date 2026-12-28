import {
  ListFilterDropdown,
  ListGroupDropdown,
  ListSortDropdown,
} from '@app/components/view-shell/ListDropdowns';
import { MobileFilterDrawer } from '@app/components/view-shell/MobileFilterDrawer';
import { t } from '@app/lib/i18n';
import { HeaderActionGroup } from '@components/app/HeaderActionGroup';
import { MobileDrawer } from '@components/app/mobile/MobileDrawer';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { Accordion } from '@kobalte/core/accordion';
import { createSignal, For, Show } from 'solid-js';
import type { ActivityFilters } from '../context/crm-context';
import type { CrmActivityViewState } from '../core/activity-view';

const SORT_OPTIONS = [
  {
    id: 'updated_at',
    get label() {
      return t('crmExtra.lastUpdated');
    },
  },
  {
    id: 'created_at',
    get label() {
      return t('crmExtra.dateCreated');
    },
  },
  {
    id: 'viewed_at',
    get label() {
      return t('crmExtra.lastViewed');
    },
  },
] satisfies { id: CrmActivityViewState['sort']; label: string }[];
const GROUP_OPTIONS = [
  {
    id: 'date',
    get label() {
      return t('crmExtra.date');
    },
  },
  {
    id: 'none',
    get label() {
      return t('crmExtra.none');
    },
  },
] satisfies { id: CrmActivityViewState['groupBy']; label: string }[];
const DIRECTION_OPTIONS = [
  {
    id: 'desc',
    get label() {
      return t('crmExtra.newestFirst');
    },
  },
  {
    id: 'asc',
    get label() {
      return t('crmExtra.oldestFirst');
    },
  },
] satisfies { id: CrmActivityViewState['direction']; label: string }[];

export function ActivityControls(props: {
  label: string;
  state: CrmActivityViewState;
  filters: ActivityFilters;
  setSort(value: CrmActivityViewState['sort']): void;
  setDirection(value: CrmActivityViewState['direction']): void;
  setGroupBy(value: CrmActivityViewState['groupBy']): void;
}) {
  const [drawerOpen, setDrawerOpen] = createSignal(false);
  return (
    <Show
      when={!isTouchDevice()}
      fallback={
        <MobileFilterDrawer
          open={drawerOpen()}
          onOpenChange={setDrawerOpen}
          triggerLabel={t('crmExtra.openFilters', { name: props.label })}
          label={t('crmExtra.listControls', { name: props.label })}
          activeCount={props.filters.activeCount()}
          onClear={props.filters.clear}
        >
          <MobileDrawer.Label class="pt-4">
            {t('crmExtra.sort')}
          </MobileDrawer.Label>
          <MobileDrawer.Section
            role="radiogroup"
            aria-label={t('crmExtra.sort')}
          >
            <For each={SORT_OPTIONS}>
              {(option) => (
                <MobileFilterDrawer.Option
                  selectionMode="single"
                  checked={props.state.sort === option.id}
                  onChange={() => props.setSort(option.id)}
                >
                  {option.label}
                </MobileFilterDrawer.Option>
              )}
            </For>
          </MobileDrawer.Section>
          <MobileDrawer.Section
            role="radiogroup"
            aria-label={t('crmExtra.direction')}
          >
            <For each={DIRECTION_OPTIONS}>
              {(option) => (
                <MobileFilterDrawer.Option
                  selectionMode="single"
                  checked={props.state.direction === option.id}
                  onChange={() => props.setDirection(option.id)}
                >
                  {option.label}
                </MobileFilterDrawer.Option>
              )}
            </For>
          </MobileDrawer.Section>
          <MobileDrawer.Label class="pt-4">
            {t('crmExtra.group')}
          </MobileDrawer.Label>
          <MobileDrawer.Section
            role="radiogroup"
            aria-label={t('crmExtra.group')}
          >
            <For each={GROUP_OPTIONS}>
              {(option) => (
                <MobileFilterDrawer.Option
                  selectionMode="single"
                  checked={props.state.groupBy === option.id}
                  onChange={() => props.setGroupBy(option.id)}
                >
                  {option.label}
                </MobileFilterDrawer.Option>
              )}
            </For>
          </MobileDrawer.Section>
          <MobileDrawer.Label class="pt-4">
            {t('crmExtra.filters')}
          </MobileDrawer.Label>
          <Accordion
            multiple
            collapsible
            defaultValue={[props.filters.groups()[0]?.id ?? 'tags']}
          >
            <For each={props.filters.groups()}>
              {(group) => (
                <MobileFilterDrawer.Section
                  value={group.id}
                  label={group.label}
                  activeCount={props.filters.selectedIds(group.id).length}
                >
                  <div
                    role={
                      group.selectionMode === 'single' ? 'radiogroup' : 'group'
                    }
                    aria-label={group.label}
                  >
                    <Show
                      when={group.createSource}
                      fallback={
                        <For each={group.options}>
                          {(option) => (
                            <MobileFilterDrawer.Option
                              selectionMode={group.selectionMode}
                              checked={props.filters.isSelected(
                                group.id,
                                option.id
                              )}
                              onChange={(checked) =>
                                props.filters.setSelected(
                                  group.id,
                                  option.id,
                                  checked
                                )
                              }
                              icon={option.icon?.()}
                            >
                              {option.label}
                            </MobileFilterDrawer.Option>
                          )}
                        </For>
                      }
                    >
                      {(createSource) => (
                        <MobileFilterDrawer.SourceOptions
                          groupId={group.id}
                          createSource={createSource()}
                          enabled={drawerOpen}
                          activeIds={() => props.filters.selectedIds(group.id)}
                          placeholder={group.searchPlaceholder}
                          onChange={(id, checked) =>
                            props.filters.setSelected(group.id, id, checked)
                          }
                        />
                      )}
                    </Show>
                  </div>
                </MobileFilterDrawer.Section>
              )}
            </For>
          </Accordion>
        </MobileFilterDrawer>
      }
    >
      <HeaderActionGroup label={t('crmExtra.filtersOf', { name: props.label })}>
        <ListFilterDropdown
          label={`Filter ${props.label}`}
          activeCount={props.filters.activeCount()}
          groups={props.filters.groups()}
          isSelected={props.filters.isSelected}
          selectedIds={props.filters.selectedIds}
          onSelectionChange={props.filters.setSelected}
          onClear={props.filters.clear}
        />
      </HeaderActionGroup>
      <HeaderActionGroup
        label={t('crmExtra.viewOptionsOf', { name: props.label })}
      >
        <ListSortDropdown
          label={`Sort ${props.label}`}
          value={props.state.sort}
          options={SORT_OPTIONS}
          onChange={props.setSort}
        />
        <ListSortDropdown
          label={t('crmExtra.sortDirection')}
          value={props.state.direction}
          options={DIRECTION_OPTIONS}
          onChange={props.setDirection}
        />
        <ListGroupDropdown
          label={t('crmExtra.groupBy')}
          value={props.state.groupBy}
          options={GROUP_OPTIONS}
          onChange={props.setGroupBy}
        />
      </HeaderActionGroup>
    </Show>
  );
}
