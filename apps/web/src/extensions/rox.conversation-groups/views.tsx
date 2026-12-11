// SolidJS views for `rox.conversation-groups`.
import type { ComponentProps } from '@macro-inc/extension-sdk';
import { For, Show } from 'solid-js';
import {
  buildSections,
  type ConversationItem,
  type GroupByMode,
  type PersistedGroupsState,
  type SortMode,
} from './groups';

export interface GroupsRailProps extends ComponentProps {
  readonly conversations?: readonly ConversationItem[];
  readonly state?: PersistedGroupsState;
}

export function GroupsRail(props: GroupsRailProps) {
  const sortMode = () =>
    (props.host.settings.get<string>('sort-mode') as SortMode) ?? 'recent';
  const groupBy = () =>
    (props.host.settings.get<string>('group-by') as GroupByMode) ?? 'status';
  const sections = () =>
    buildSections(
      props.conversations ?? [],
      sortMode(),
      groupBy(),
      props.state ?? { manualOrder: [], customGroups: [], collapsedIds: [] }
    );

  return (
    <nav data-ext-panel="rox.conversation-groups/groups-rail">
      <h3>{props.host.ui.t('panel_groups')}</h3>
      <For each={sections()}>
        {(section) => (
          <section
            data-group-id={section.id}
            data-collapsed={String(section.collapsed)}
          >
            <header>
              {section.title} ({section.items.length})
            </header>
            <Show when={!section.collapsed}>
              <ul>
                <For each={section.items}>
                  {(conv) => (
                    <li data-conversation-id={conv.id}>{conv.title}</li>
                  )}
                </For>
              </ul>
            </Show>
          </section>
        )}
      </For>
    </nav>
  );
}

export function SettingsPage(props: ComponentProps) {
  return (
    <section data-ext-settings="rox.conversation-groups">
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <p>
        {props.host.ui.t('setting_sort-mode_label')}:{' '}
        {String(props.host.settings.get('sort-mode'))}
      </p>
      <p>
        {props.host.ui.t('setting_group-by_label')}:{' '}
        {String(props.host.settings.get('group-by'))}
      </p>
      <p>
        {props.host.ui.t('setting_confirm-bulk_label')}:{' '}
        {String(props.host.settings.get('confirm-bulk'))}
      </p>
    </section>
  );
}
