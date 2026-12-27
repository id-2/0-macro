import { ManagedByIndicator } from '@app/features/account-manager/managed-by-indicator';
import {
  useCalendarTeamSharingFlag,
  useCalendarTimeZoneSettingFlag,
} from '@app/features/calendar/hooks/use-calendar-ui-flag';
import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { t } from '@app/lib/i18n';
import { useLogout } from '@core/auth/logout';
import { UserIcon } from '@core/component/UserIcon';
import {
  enableAgentNotifications,
  enableConversationDefaults,
  enableRoxSettingsVariantC,
  enableCustomTaskStatuses,
  enableWhatsappLinked,
  isFeatureEnabled,
} from '@core/constant/featureFlags';
import type { SettingsTab } from '@core/constant/SettingsState';
import {
  type SettingsTabGroup,
  useSettingsTabs,
} from '@core/constant/settingsTabsConfig';
import { useEmail, useUserId } from '@core/context/user';
import { fireAndForget } from '@core/util/fireAndForget';
import { useOutlookAvailable } from '@queries/auth/outlook-link';
import { isRealNamePart, useOwnUserName } from '@queries/auth/user-name-self';
import { useRoxComputersRollout } from '@queries/computers/computers';
import { createSignal, Show, Suspense } from 'solid-js';
import { useMobileSettings } from './context/mobile-settings';
import { MobileSettingsSheet } from './MobileSettingsSheet';
import { AccountScopeProvider, ScopeSwitcher } from './rox-account';
import { SettingsTabContent } from './SettingsTabContent';
import { TeamSidebarAction } from './TeamSidebarAction';
import { useTeamSettingsGroups } from './teamSettingsGroups';
import {
  getHubLabel,
  hubSubTabToLegacyTab,
  resolveHubTarget,
  resolveSearchResultTarget,
  SETTINGS_HUB_ITEMS,
  type SettingsHubId,
} from './variant-c/hub-config';
import { SettingsHubContent } from './variant-c/SettingsHubContent';

export function MobileSettings() {
  const settings = useMobileSettings();
  const macroComputers = useRoxComputersRollout();
  const agentNotifications = useFeatureFlag(enableAgentNotifications);
  const whatsappLinked = useFeatureFlag(enableWhatsappLinked);
  const conversationDefaults = useFeatureFlag(enableConversationDefaults);
  const customTaskStatuses = useFeatureFlag(enableCustomTaskStatuses);
  const calendarTimeZone = useCalendarTimeZoneSettingFlag();
  const calendarTeamSharing = useCalendarTeamSharingFlag();
  // Always mounted on phones; read the providers only once settings open.
  const outlook = useOutlookAvailable(settings.open);
  const variantCEnabled = () => isFeatureEnabled(enableRoxSettingsVariantC);
  const [subTabOverride, setSubTabOverride] = createSignal<{
    page: SettingsTab;
    hub: SettingsHubId;
    subTab: string;
  }>();
  const { groups, searchGroups, isAvailable } = useSettingsTabs();
  const navGroups = useTeamSettingsGroups(groups);
  const displayGroups = (): SettingsTabGroup[] => {
    if (!variantCEnabled()) return navGroups();
    return [
      {
        id: 'variant-c-hubs',
        label: t('settingsNav.settings'),
        items: SETTINGS_HUB_ITEMS.map((hub) => ({
          tab: hub.defaultTab,
          label: hub.label,
          englishLabel: hub.englishLabel,
          icon: hub.icon,
          keywords: [hub.englishLabel],
        })),
      },
    ];
  };
  const userId = useUserId();
  const email = useEmail();
  const name = useOwnUserName();
  const logout = useLogout();
  const displayName = () => {
    const value = name();
    return (
      [value?.first_name, value?.last_name].filter(isRealNamePart).join(' ') ||
      email()?.split('@')[0] ||
      t('settingsNav.yourAccount')
    );
  };

  return (
<<<<<<< HEAD
    <AccountScopeProvider>
      <MobileSettingsSheet
        open={settings.open()}
        page={settings.page()}
        groups={displayGroups()}
        searchGroups={searchGroups()}
        action={variantCEnabled() ? <TeamSidebarAction /> : undefined}
        isPageAvailable={
          variantCEnabled()
            ? (page) => {
                const target = resolveHubTarget(page);
                if (target.hub === 'admin') return isAvailable('Admin');
                return (
                  isAvailable(
                    hubSubTabToLegacyTab(target.hub, target.subTab)
                  ) ||
                  isAvailable(page) ||
                  searchGroups().some((g) =>
                    g.items.some((i) => i.tab === page)
                  )
                );
              }
            : undefined
        }
        resolvePageLabel={
          variantCEnabled()
            ? (page) => getHubLabel(resolveHubTarget(page).hub)
            : undefined
        }
        onSelectSearchResult={
          variantCEnabled()
            ? (result) => {
                const target = resolveSearchResultTarget(result);
                setSubTabOverride({
                  page: result.tab,
                  hub: target.hub,
                  subTab: target.subTab,
                });
                settings.selectPage(result.tab);
              }
            : undefined
        }
        emailRowStyle={false}
        outlook={outlook()}
        macroComputers={macroComputers().enabled}
        agentNotifications={agentNotifications().enabled}
        whatsappLinked={whatsappLinked().enabled}
        calendarTimeZone={calendarTimeZone()}
        calendarTeamSharing={calendarTeamSharing()}
        conversationDefaults={conversationDefaults().enabled}
        name={displayName()}
        email={email() ?? ''}
        headerAccessory={
          <ScopeSwitcher
            compact
            onCreateTeam={() => settings.selectPage('Team Workspace')}
            onJoinTeam={() => settings.selectPage('Team Workspace')}
          />
        }
        avatar={
          <Suspense fallback={<span>{displayName().slice(0, 1)}</span>}>
            <Show
              when={userId()}
              keyed
              fallback={<span>{displayName().slice(0, 1)}</span>}
            >
              {(id) => (
                <UserIcon
                  id={id}
                  size="fill"
                  suppressClick
                  showTooltip={false}
                />
              )}
            </Show>
          </Suspense>
        }
        onClose={settings.close}
        onNavigate={(nextPage) => {
          setSubTabOverride(undefined);
          settings.selectPage(nextPage);
        }}
        onLogout={() => {
          fireAndForget(logout(), 'logout');
        }}
        renderPage={(page) => (
||||||| 969dd62ca1
    <MobileSettingsSheet
      open={settings.open()}
      page={settings.page()}
      groups={navGroups()}
      searchGroups={searchGroups()}
      emailRowStyle={false}
      outlook={outlook()}
      macroComputers={macroComputers().enabled}
      agentNotifications={agentNotifications().enabled}
      whatsappLinked={whatsappLinked().enabled}
      calendarTimeZone={calendarTimeZone()}
      calendarTeamSharing={calendarTeamSharing()}
      conversationDefaults={conversationDefaults().enabled}
      name={displayName()}
      email={email() ?? ''}
      avatar={
        <Suspense fallback={<span>{displayName().slice(0, 1)}</span>}>
=======
    <MobileSettingsSheet
      open={settings.open()}
      page={settings.page()}
      groups={navGroups()}
      searchGroups={searchGroups()}
      emailRowStyle={false}
      outlook={outlook()}
      macroComputers={macroComputers().enabled}
      agentNotifications={agentNotifications().enabled}
      whatsappLinked={whatsappLinked().enabled}
      calendarTimeZone={calendarTimeZone()}
      calendarTeamSharing={calendarTeamSharing()}
      conversationDefaults={conversationDefaults().enabled}
      customTaskStatuses={customTaskStatuses().enabled}
      name={displayName()}
      email={email() ?? ''}
      avatar={
        <Suspense fallback={<span>{displayName().slice(0, 1)}</span>}>
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
          <Show
            when={variantCEnabled()}
            fallback={
              <SettingsTabContent tab={page} teamId={settings.teamId()} phone />
            }
          >
            {(() => {
              const target = () => {
                const base = resolveHubTarget(page);
                const override = subTabOverride();
                return override &&
                  override.page === page &&
                  override.hub === base.hub
                  ? { hub: override.hub, subTab: override.subTab }
                  : base;
              };
              return (
                <SettingsHubContent
                  hub={target().hub}
                  subTab={target().subTab}
                  onSubTabChange={(nextSubTab) => {
                    const hub = target().hub;
                    const nextPage = hubSubTabToLegacyTab(hub, nextSubTab);
                    setSubTabOverride({
                      page: nextPage,
                      hub,
                      subTab: nextSubTab,
                    });
                    settings.selectPage(nextPage);
                  }}
                  teamId={settings.teamId()}
                  phone
                />
              );
            })()}
          </Show>
<<<<<<< HEAD
        )}
      />
    </AccountScopeProvider>
||||||| 969dd62ca1
        </Suspense>
      }
      onClose={settings.close}
      onNavigate={settings.selectPage}
      onLogout={() => {
        fireAndForget(logout(), 'logout');
      }}
      renderPage={(page) => (
        <SettingsTabContent tab={page} teamId={settings.teamId()} phone />
      )}
    />
=======
        </Suspense>
      }
      accountNotice={<ManagedByIndicator />}
      onClose={settings.close}
      onNavigate={settings.selectPage}
      onLogout={() => {
        fireAndForget(logout(), 'logout');
      }}
      renderPage={(page) => (
        <SettingsTabContent tab={page} teamId={settings.teamId()} phone />
      )}
    />
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
  );
}
