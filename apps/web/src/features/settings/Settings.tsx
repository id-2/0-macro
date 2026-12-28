import {
  useViewShell,
  ViewShell,
  ViewSidebar,
} from '@app/components/view-shell';
import {
  useCalendarTeamSharingFlag,
  useCalendarTimeZoneSettingFlag,
} from '@app/features/calendar/hooks/use-calendar-ui-flag';
import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { t } from '@app/lib/i18n';
import {
  createSearchParams,
  useParams,
  useNavigate as useSplitNavigate,
} from '@app/lib/split-router';
import { MobileTopEdgeFade } from '@components/app/mobile/MobileEdgeFade';
import { PillTabs } from '@components/app/mobile/PillTabs';
import { SplitPanel } from '@components/app/split-panel';
import {
  enableAgentNotifications,
  enableConversationDefaults,
  enableCustomTaskStatuses,
  enableRoxSettingsVariantC,
  enableWhatsappLinked,
  isFeatureEnabled,
} from '@core/constant/featureFlags';
import {
  type SettingsTab,
  useSettingsState,
} from '@core/constant/SettingsState';
import {
  settingsSlugToTab,
  settingsTabToSlug,
  useSettingsTabs,
} from '@core/constant/settingsTabsConfig';
import { registerHotkey, useHotkeyDOMScope } from '@core/hotkey/hotkeys';
import { setActiveScope } from '@core/hotkey/state';
import { isMobile } from '@core/mobile/isMobile';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import {
  activeTabId,
  setActiveTabId,
  setSettingsTarget,
  settingsTarget,
} from '@core/signal/settingsTab';
import { fireAndForget } from '@core/util/fireAndForget';
import { isPlatform } from '@core/util/platform';
import CaretRightIcon from '@icon/system/regular/caret-right.svg';
import ShieldIcon from '@icon/system/regular/shield-check.svg';
import { useOutlookAvailable } from '@queries/auth/outlook-link';
import { useRoxComputersRollout } from '@queries/computers/computers';
import { useSearchParams } from '@solidjs/router';
import {
  createEffect,
  createMemo,
  createRenderEffect,
  createSignal,
  type JSX,
  Match,
  onCleanup,
  onMount,
  Show,
  Switch,
  untrack,
} from 'solid-js';
import { createHttpOwnerAdminClient } from '../owner-admin/client';
import { SettingsSearchTarget } from './components/settings-search-target';
import { SettingsSidebar } from './components/settings-sidebar';
import {
  COMPUTER_SETUP_PARAM,
  parseComputerSetupParam,
  requestComputerSetup,
} from './computers/primitives/setup-request';
import { useMobileSettings } from './context/mobile-settings';
import {
  type SettingsSearchResult,
  searchSettings,
} from './core/settings-search';
import { AccountScopeProvider, ScopeSwitcher } from './rox-account';
import { SettingsTabContent } from './SettingsTabContent';
import { TeamSidebarAction } from './TeamSidebarAction';
import { useTeamSettingsGroups } from './teamSettingsGroups';
import {
  hubSubTabToLegacyTab,
  resolveSearchResultTarget,
  SETTINGS_HUB_ITEMS,
  type SettingsHubId,
} from './variant-c/hub-config';
import { registerHubHotkeys } from './variant-c/hub-hotkeys';
import {
  routedHubTarget,
  settingsHubPath,
  settingsHubSearch,
} from './variant-c/hub-route';
import { SettingsHubContent } from './variant-c/SettingsHubContent';
import { SettingsSidebarV2 } from './variant-c/SettingsSidebarV2';

export function SettingsPanelComponentWrapper() {
  const params = useParams<{ tab?: string }>();

  // Sync the active page from the docked split's URL (`settings/<slug>`). Read
  // the live URL reactively — not static mount props — so browser back/forward
  // and direct navigation stay in sync: reconcile reuses this component on
  // same-key changes, so it never remounts to pick up a new tab. Using
  // createRenderEffect (runs during render) matches the previous synchronous set
  // so the layout URL-sync never observes a stale tab on first paint, and the
  // activeTabId read is untracked so a tab click (which sets it, then updates
  // the URL) isn't reverted by this effect firing before the URL catches up.
  createRenderEffect(() => {
    const tab = settingsSlugToTab(params.tab ?? '') ?? 'Account';

    if (untrack(activeTabId) !== tab) setActiveTabId(tab);
  });

  return (
    <Show when={!isMobile()} fallback={<MobileSettingsDeepLink />}>
      <SettingsPanel />
    </Show>
  );
}

/** Old settings URLs still open their section, over the restored app surface. */
function MobileSettingsDeepLink() {
  const params = useParams<{ tab?: string; teamId?: string }>();
  const mobileSettings = useMobileSettings();
  const [searchParams] = useSearchParams();
  const [hubSearch] = createSearchParams(settingsHubSearch);
  const { restoreMobileDeepLink } = useSettingsState();

  onMount(() => {
    // Restoring the app surface drops the URL, so a computer setup link is
    // handed to Settings → Machines first.
    const computerId = parseComputerSetupParam(
      searchParams[COMPUTER_SETUP_PARAM]
    );
    if (computerId) requestComputerSetup(computerId);
    setSettingsTarget(undefined);
    const tab = settingsSlugToTab(params.tab ?? '') ?? 'Account';
    mobileSettings.openSettings(
      tab,
      params.teamId,
      routedHubTarget(tab, hubSearch.tab).subTab
    );
    restoreMobileDeepLink();
  });

  return null;
}

type SettingsPanelProps = {
  hide?: boolean;
};

export function SettingsPanel(props: SettingsPanelProps) {
  const { closeSettings, activeTabId, selectTab } = useSettingsState();
  const params = useParams<{ teamId?: string }>();
  const splitNavigate = useSplitNavigate();
  const { groups, searchGroups, isAvailable } = useSettingsTabs();
  const variantCEnabled = () => isFeatureEnabled(enableRoxSettingsVariantC);
  const [hubSearch] = createSearchParams(settingsHubSearch);
  const navGroups = useTeamSettingsGroups(groups);
  // Hotkeys and touch pills follow the visible nav, which hides team pages
  // from people without a team.
  const navTabs = createMemo(() => navGroups().flatMap((group) => group.items));
  const agentNotifications = useFeatureFlag(enableAgentNotifications);
  const whatsappLinked = useFeatureFlag(enableWhatsappLinked);
  const conversationDefaults = useFeatureFlag(enableConversationDefaults);
  const customTaskStatuses = useFeatureFlag(enableCustomTaskStatuses);
  const calendarTimeZone = useCalendarTimeZoneSettingFlag();
  const calendarTeamSharing = useCalendarTeamSharingFlag();
  const outlook = useOutlookAvailable();
  const macroComputers = useRoxComputersRollout();

  const activeHubTarget = createMemo(() =>
    routedHubTarget(activeTabId() ?? 'Account', hubSearch.tab)
  );

  const activeNavigationTab = () =>
    variantCEnabled() ? activeHubTarget().hub : activeTabId();

  const [searchQuery, setSearchQuery] = createSignal('');
  const [searchSelection, setSearchSelection] =
    createSignal<SettingsSearchResult>();
  const searchResults = createMemo(() =>
    searchSettings(searchGroups(), searchQuery(), {
      outlook: outlook(),
      macroComputers: macroComputers().enabled,
      desktopDownload: !isPlatform('desktop'),
      agentNotifications: agentNotifications().enabled,
      whatsappLinked: whatsappLinked().enabled,
      calendarTimeZone: calendarTimeZone(),
      calendarTeamSharing: calendarTeamSharing(),
      conversationDefaults: conversationDefaults().enabled,
      customTaskStatuses: customTaskStatuses().enabled,
    })
  );

  // The picked search result, while the page or hub section it is on shows.
  const shownSearchSelection = () => {
    const result = searchSelection();
    if (!result) return;
    if (!variantCEnabled()) {
      return result.tab === activeTabId() ? result : undefined;
    }
    const target = resolveSearchResultTarget(result);
    const shown = activeHubTarget();
    return target.hub === shown.hub && target.subTab === shown.subTab
      ? result
      : undefined;
  };

  const isItemActive = (tab: SettingsTab) => activeTabId() === tab;

  // Set up hotkey scope for settings panel
  const [attachHotkeys, settingsHotkeyScope] = useHotkeyDOMScope('settings');
  let settingsContainerRef: HTMLDivElement | undefined;

  // Drop any prior search hit when an external target takes over so clearing
  // the target at the end of its reveal window does not jump back to it, and
  // keep the settings hotkey scope active even while a lazy target loads.
  createEffect(() => {
    if (!settingsTarget()) return;
    setSearchSelection(undefined);
    if (
      settingsContainerRef?.getAttribute('data-hotkey-scope') ===
      settingsHotkeyScope
    ) {
      setActiveScope(settingsHotkeyScope);
    }
  });

  onMount(() => {
    if (!settingsContainerRef) return;
    attachHotkeys(settingsContainerRef);
    // Activate the "settings" hotkey scope immediately so Escape (and the
    // other settings hotkeys) work as soon as the panel opens — including
    // while a lazy target is still loading without moving DOM focus.
    setActiveScope(settingsHotkeyScope);
    if (!settingsTarget()) settingsContainerRef.focus();
  });

  function handleEscapeKey() {
    if (searchQuery()) {
      setSearchQuery('');
      setSearchSelection(undefined);
    } else closeSettings();
    return true;
  }

  // Register Escape key to close settings
  registerHotkey({
    keyDownHandler: handleEscapeKey,
    description: () => t('settingsNav.closeSettings'),
    scopeId: settingsHotkeyScope,
    hotkey: 'escape',
  });

  const selectRoutedTab = (tab: SettingsTab) => {
    setSearchSelection(undefined);
    selectTab(tab, (next) => {
      fireAndForget(
        splitNavigate(`/settings/${settingsTabToSlug(next)}`),
        'settings'
      );
    });
  };

  const selectVariantCHub = (
    hub: SettingsHubId,
    tab: SettingsTab,
    subTab: string
  ) => {
    setSearchSelection(undefined);
    selectTab(tab, (next) => {
      fireAndForget(
        splitNavigate(settingsHubPath(hub, next, subTab)),
        'settings'
      );
    });
  };

  if (variantCEnabled()) {
    registerHubHotkeys(settingsHotkeyScope, (hub) =>
      selectVariantCHub(hub.id, hub.defaultTab, hub.defaultSubTab)
    );
  }

  const handleVariantCSubTab = (subTab: string) => {
    const hub = activeHubTarget().hub;
    const legacyTab = hubSubTabToLegacyTab(hub, subTab);
    selectVariantCHub(hub, legacyTab, subTab);
  };

  const handleTabChange = (value: string) => {
    if (variantCEnabled()) {
      const hub = SETTINGS_HUB_ITEMS.find((item) => item.id === value);
      if (hub) {
        selectVariantCHub(hub.id, hub.defaultTab, hub.defaultSubTab);
      }
      return;
    }
    if (navTabs().some((tab) => tab.tab === value)) {
      selectRoutedTab(value as SettingsTab);
    }
  };

  // Tab list for the touch pill strip.
  const tabItems = () =>
    variantCEnabled()
      ? SETTINGS_HUB_ITEMS.map((hub) => ({ value: hub.id, label: hub.label }))
      : navTabs().map((tab) => ({ value: tab.tab, label: tab.label }));

  const content = () => (
    <Show when={activeTabId()}>
      {(tab) => (
        <SettingsSearchTarget result={shownSearchSelection()}>
          <Show
            when={variantCEnabled()}
            fallback={<SettingsTabContent tab={tab()} teamId={params.teamId} />}
          >
            <SettingsHubContent
              hub={activeHubTarget().hub}
              subTab={activeHubTarget().subTab}
              onSubTabChange={handleVariantCSubTab}
              teamId={params.teamId}
            />
          </Show>
        </SettingsSearchTarget>
      )}
    </Show>
  );

  return (
    <AccountScopeProvider>
      <div
        class="size-full flex flex-col outline-none"
        classList={{ invisible: props.hide }}
        tabIndex={0}
        data-settings-panel
        ref={settingsContainerRef}
      >
        <SplitPanel.Root>
          <SplitPanel.Body>
            <ViewShell.Root
              asidePreferenceKey="settings"
              asidePinned={isTouchDevice()}
              resizable
              aside={{ preserveDuringResize: false }}
              main={{ preferredWidth: 960 }}
            >
              <ViewShell.Aside>
                <Show
                  when={variantCEnabled()}
                  fallback={
                    <SettingsSidebar
                      groups={navGroups()}
                      results={searchResults()}
                      selectedResultId={shownSearchSelection()?.id}
                      onSelectResult={(result) => {
                        selectRoutedTab(result.tab);
                        setSearchSelection({ ...result });
                      }}
                      searchable={!isTouchDevice()}
                      searchQuery={searchQuery()}
                      onSearchQueryChange={setSearchQuery}
                      isItemActive={isItemActive}
                      onSelect={selectRoutedTab}
                      action={
                        <div class="flex flex-col gap-2 px-1 pb-1">
                          <ScopeSwitcher
                            compact
                            onCreateTeam={() =>
                              selectRoutedTab('Team Workspace')
                            }
                            onJoinTeam={() => selectRoutedTab('Team Workspace')}
                          />
                          <TeamSidebarAction />
                          <OwnerConsoleSidebarShortcut
                            onOpen={() =>
                              fireAndForget(
                                splitNavigate('/owner/overview'),
                                'owner-console'
                              )
                            }
                          />
                        </div>
                      }
                    />
                  }
                >
                  <SettingsSidebarV2
                    activeHub={activeHubTarget().hub}
                    results={searchResults()}
                    selectedResultId={shownSearchSelection()?.id}
                    onSelectResult={(result) => {
                      setSearchSelection({ ...result });
                    }}
                    searchable={!isTouchDevice()}
                    searchQuery={searchQuery()}
                    onSearchQueryChange={setSearchQuery}
                    onSelectHub={selectVariantCHub}
                    showAdmin={isAvailable('Admin')}
                    showApps={
                      isAvailable('Downloads') || isAvailable('Native App')
                    }
                    appsTab={
                      isAvailable('Downloads') ? 'Downloads' : 'Native App'
                    }
                    action={
                      <div class="flex flex-col gap-2 px-1 pb-1">
                        <ScopeSwitcher
                          compact
                          onCreateTeam={() =>
                            selectVariantCHub(
                              'team',
                              'Team Workspace',
                              'general'
                            )
                          }
                          onJoinTeam={() =>
                            selectVariantCHub(
                              'team',
                              'Team Workspace',
                              'general'
                            )
                          }
                        />
                        <TeamSidebarAction />
                        <OwnerConsoleSidebarShortcut
                          onOpen={() =>
                            fireAndForget(
                              splitNavigate('/owner/overview'),
                              'owner-console'
                            )
                          }
                        />
                      </div>
                    }
                  />
                </Show>
              </ViewShell.Aside>
              <ViewShell.Main class="relative">
                <SettingsMainContent
                  tabs={tabItems()}
                  value={activeNavigationTab()}
                  onTabChange={handleTabChange}
                >
                  {content()}
                </SettingsMainContent>
              </ViewShell.Main>
            </ViewShell.Root>
          </SplitPanel.Body>
        </SplitPanel.Root>
      </div>
    </AccountScopeProvider>
  );
}

type SettingsMainContentProps = {
  tabs: { value: string; label: string }[];
  value: string | undefined;
  onTabChange: (value: string) => void;
  children: JSX.Element;
};

/**
 * Wide touch panes keep the sidebar docked beside the page, like desktop;
 * narrow touch panes switch pages from pills and open the sidebar as an overlay.
 */
function SettingsMainContent(props: SettingsMainContentProps) {
  const shell = useViewShell();
  const showPills = () => isTouchDevice() && !!shell.breakpoints.narrow?.();
  return (
    <>
      <Switch>
        <Match when={!isTouchDevice()}>
          <SettingsNavigationBar />
        </Match>
        <Match when={showPills()}>
          <header class="pointer-events-none absolute inset-x-0 top-0 z-split-panel-chrome flex min-w-0 pt-[calc(var(--safe-top,0px)+0.5rem)]">
            <PillTabs
              scrollable
              class="w-full"
              contentClass="px-(--mobile-chrome-gutter)"
              leading={
                <ViewSidebar.Toggle action="expand" presentation="pill" />
              }
              items={props.tabs}
              value={props.value}
              onChange={props.onTabChange}
            />
          </header>
        </Match>
      </Switch>
      <div
        class="relative min-h-0 flex-1 overflow-hidden"
        style={
          showPills()
            ? {
                '--mobile-content-inset-top':
                  'calc(var(--safe-top, 0px) + 3.75rem)',
              }
            : undefined
        }
      >
        {props.children}
        <Show when={isTouchDevice()}>
          <MobileTopEdgeFade />
        </Show>
      </div>
    </>
  );
}

/** Reserve toolbar space only when the navigation controls are visible. */
function SettingsNavigationBar() {
  const shell = useViewShell();
  return (
    <Show when={shell.aside.isCollapsed() || shell.aside.isOverlay()}>
      <ViewShell.TopBar />
    </Show>
  );
}

/**
 * Visible only to server-admitted platform owners/admins (e.g. hi@rox.one or
 * accounts granted access via `/app/owner/admins`). Opens `/owner/overview`
 * natively inside the Rox app without requiring a manual URL.
 */
function OwnerConsoleSidebarShortcut(props: { onOpen: () => void }) {
  const [admitted, setAdmitted] = createSignal(false);

  const controller = new AbortController();
  onCleanup(() => controller.abort());

  onMount(() => {
    const client = createHttpOwnerAdminClient();
    client
      .fetchSession({ signal: controller.signal })
      .then(() => {
        if (!controller.signal.aborted) setAdmitted(true);
      })
      .catch(() => {
        // Non-owners receive 401/403; keep the shortcut completely hidden.
      });
  });

  return (
    <Show when={admitted()}>
      <button
        type="button"
        class="group flex h-8 w-full items-center gap-2 rounded-lg px-2 text-left text-xs text-ink-muted outline-none transition-colors hover:bg-hover hover:text-ink focus-visible:bg-hover focus-visible:text-ink focus-visible:ring-2 focus-visible:ring-accent/40 active:bg-active touch:h-11"
        onClick={() => props.onOpen()}
      >
        <ShieldIcon aria-hidden="true" class="size-4 shrink-0" />
        <span class="min-w-0 flex-1">{t('settingsNav.ownerConsole')}</span>
        <CaretRightIcon
          aria-hidden="true"
          class="size-3 shrink-0 transition-transform group-hover:translate-x-0.5 motion-reduce:transition-none"
        />
      </button>
    </Show>
  );
}
