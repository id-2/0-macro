import { SearchBar, ViewSidebar } from '@app/components/view-shell';
import { t } from '@app/lib/i18n';
import type { SettingsTab } from '@core/constant/SettingsState';
import BugIcon from '@icon/system/regular/bug.svg';
import DesktopIcon from '@icon/system/regular/desktop.svg';
import { pressHandlers } from '@ui';
import { children, For, type JSX, Show } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { MachinesRequestBadge } from '../components/machines-request-badge';
import { SettingsSearchResults } from '../components/settings-search-results';
import type { SettingsSearchResult } from '../core/settings-search';
import {
  resolveSearchResultTarget,
  SETTINGS_HUB_ITEMS,
  type SettingsHubId,
} from './hub-config';

type SettingsSidebarV2Props = {
  activeHub: SettingsHubId;
  results: SettingsSearchResult[];
  selectedResultId?: string;
  onSelectResult: (result: SettingsSearchResult) => void;
  searchable: boolean;
  searchQuery: string;
  onSearchQueryChange: (query: string) => void;
  onSelectHub: (hub: SettingsHubId, tab: SettingsTab, subTab: string) => void;
  showAdmin: boolean;
  showApps?: boolean;
  appsTab?: SettingsTab;
  action?: JSX.Element;
};

/**
 * Variant C flat 8-hub navigation sidebar with hotkeys 1-8, instant search,
 * top Team action, and footer links for Apps/Updates and Staff Debug.
 */
export function SettingsSidebarV2(props: SettingsSidebarV2Props) {
  const action = children(() => props.action);
  let root: HTMLDivElement | undefined;

  return (
    <ViewSidebar.Root
      ref={root}
      aria-label={t('settingsNav.settingsNavigation')}
      data-settings-sidebar-v2
    >
      <ViewSidebar.Header>
        <div class="flex min-w-0 items-center gap-1">
          <ViewSidebar.CloseButton class="shrink-0" />
          <ViewSidebar.Title>{t('settingsNav.settings')}</ViewSidebar.Title>
        </div>
      </ViewSidebar.Header>

      <Show when={props.searchable}>
        <ViewSidebar.Primary>
          <SearchBar
            label={t('settingsNav.searchSettings')}
            placeholder={t('settingsNav.searchSettingsAndTabs')}
            autocomplete="off"
            value={props.searchQuery}
            onValueChange={props.onSearchQueryChange}
            size="sm"
            onEscape={() => props.onSearchQueryChange('')}
            onKeyDown={(event) => {
              if (event.key === 'ArrowDown') {
                const first =
                  root?.querySelector<HTMLButtonElement>('nav button');
                if (first) {
                  event.preventDefault();
                  first.focus();
                }
              }
            }}
          />
        </ViewSidebar.Primary>
      </Show>

      <ViewSidebar.Content>
        <Show when={action() && !props.searchQuery.trim()}>
          <ViewSidebar.Nav aria-label={t('settingsNav.teamActions')}>
            {action()}
          </ViewSidebar.Nav>
        </Show>

        <Show
          when={!props.searchQuery.trim()}
          fallback={
            <SettingsSearchResults
              results={props.results}
              selectedId={props.selectedResultId}
              onSelect={(result) => {
                const target = resolveSearchResultTarget(result);
                // Navigate first (which clears stale searchSelection), then record
                // the selected result so SettingsSearchTarget scrolls & highlights it.
                props.onSelectHub(target.hub, result.tab, target.subTab);
                props.onSelectResult(result);
              }}
            />
          }
        >
          <section class="flex min-w-0 flex-col gap-0.5">
            <h2 class="flex h-7 min-w-0 items-center justify-between px-(--sidebar-item-inset) text-xs font-medium text-ink/50">
              <span>{t('settingsNav.hubSectionsLabel')}</span>
            </h2>
            <ViewSidebar.Nav aria-label="Settings sections">
              <For each={SETTINGS_HUB_ITEMS}>
                {(hub) => {
                  const isActive = () => props.activeHub === hub.id;
                  return (
                    <ViewSidebar.Item
                      active={isActive()}
                      class="text-ink"
                      data-settings-hub={hub.id}
                      {...pressHandlers(() =>
                        props.onSelectHub(
                          hub.id,
                          hub.defaultTab,
                          hub.defaultSubTab
                        )
                      )}
                    >
                      <ViewSidebar.Icon>
                        <Dynamic component={hub.icon} class="size-4" />
                      </ViewSidebar.Icon>
                      <span class="min-w-0 flex-1 truncate">{hub.label}</span>
                      <Show
                        when={hub.id === 'ai'}
                        fallback={
                          <span class="text-[11px] text-ink/35 tabular-nums">
                            {hub.hotkey}
                          </span>
                        }
                      >
                        <MachinesRequestBadge />
                      </Show>
                    </ViewSidebar.Item>
                  );
                }}
              </For>
            </ViewSidebar.Nav>
          </section>
        </Show>
      </ViewSidebar.Content>

      <div class="mt-auto flex flex-col gap-0.5 border-t border-edge-muted px-2 py-2">
        <Show when={props.showApps !== false}>
          <ViewSidebar.Item
            active={false}
            class="text-ink-muted hover:text-ink"
            data-settings-footer="apps"
            {...pressHandlers(() =>
              props.onSelectHub('account', props.appsTab ?? 'Downloads', 'apps')
            )}
          >
            <ViewSidebar.Icon>
              <DesktopIcon class="size-4" />
            </ViewSidebar.Icon>
            <span class="min-w-0 flex-1 truncate">
              {t('settingsNav.footerApps')}
            </span>
          </ViewSidebar.Item>
        </Show>
        <Show when={props.showAdmin}>
          <ViewSidebar.Item
            active={props.activeHub === 'admin'}
            class="text-ink-muted hover:text-ink"
            data-settings-footer="admin"
            {...pressHandlers(() =>
              props.onSelectHub('admin', 'Admin', 'debug')
            )}
          >
            <ViewSidebar.Icon>
              <BugIcon class="size-4" />
            </ViewSidebar.Icon>
            <span class="min-w-0 flex-1 truncate">
              {t('settingsNav.footerDebug')}
            </span>
          </ViewSidebar.Item>
        </Show>
      </div>
    </ViewSidebar.Root>
  );
}
