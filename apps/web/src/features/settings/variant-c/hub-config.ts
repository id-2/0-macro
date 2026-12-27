import { t } from '@app/lib/i18n';
import type { SettingsTab } from '@core/constant/SettingsState';
import { settingsTabToSlug } from '@core/constant/settingsTabsConfig';
import BellIcon from '@icon/system/regular/bell-simple.svg';
import CreditCardIcon from '@icon/system/regular/credit-card.svg';
import PlugIcon from '@icon/system/regular/plug.svg';
import AgentIcon from '@icon/system/regular/sparkle.svg';
import SwatchesIcon from '@icon/system/regular/swatches.svg';
import TrayIcon from '@icon/system/regular/tray.svg';
import UserIcon from '@icon/system/regular/user.svg';
import UsersThreeIcon from '@icon/system/regular/users-three.svg';
import type { Component } from 'solid-js';
import { settingsHubSearch } from '../settings-hub-search';

export type SettingsHubId =
  | 'account'
  | 'appearance'
  | 'notifications'
  | 'billing'
  | 'team'
  | 'communications'
  | 'ai'
  | 'integrations'
  | 'admin';

export type SettingsHubSubTab = {
  id: string;
  readonly label: string;
  legacyTab: SettingsTab;
  showBadge?: 'machines';
};

export type SettingsHubItem = {
  id: Exclude<SettingsHubId, 'admin'>;
  readonly label: string;
  englishLabel: string;
  hotkey: string;
  slug: string;
  defaultTab: SettingsTab;
  defaultSubTab: string;
  icon: Component<{ class?: string; triggerAnimation?: boolean }>;
  subTabs: readonly SettingsHubSubTab[];
};

export const SETTINGS_HUB_ITEMS: readonly SettingsHubItem[] = [
  {
    id: 'account',
    get label() {
      return t('settingsNav.hubAccount');
    },
    englishLabel: 'Account & Access',
    hotkey: '1',
    slug: 'account',
    defaultTab: 'Account',
    defaultSubTab: 'profile',
    icon: UserIcon,
    subTabs: [
      {
        id: 'overview',
        get label() {
          return t('settingsNav.subTabOverview');
        },
        legacyTab: 'Rox Overview',
      },
      {
        id: 'profile',
        get label() {
          return t('settingsNav.subTabProfile');
        },
        legacyTab: 'Account',
      },
      {
        id: 'privacy',
        get label() {
          return t('settingsNav.subTabPrivacy');
        },
        legacyTab: 'Profile & Privacy',
      },
      {
        id: 'security',
        get label() {
          return t('settingsNav.subTabSecurity');
        },
        legacyTab: 'Security & Devices',
      },
      {
        id: 'storage',
        get label() {
          return t('settingsNav.subTabStorage');
        },
        legacyTab: 'Drive Storage',
      },
      {
        id: 'apps',
        get label() {
          return t('settingsNav.subTabApps');
        },
        legacyTab: 'Downloads',
      },
    ],
  },
  {
    id: 'appearance',
    get label() {
      return t('settingsNav.hubAppearance');
    },
    englishLabel: 'Appearance & Navigation',
    hotkey: '2',
    slug: 'appearance',
    defaultTab: 'Appearance',
    defaultSubTab: 'themes',
    icon: SwatchesIcon,
    subTabs: [
      {
        id: 'themes',
        get label() {
          return t('settingsNav.subTabThemes');
        },
        legacyTab: 'Appearance',
      },
      {
        id: 'navigation',
        get label() {
          return t('settingsNav.subTabNavigation');
        },
        legacyTab: 'Appearance',
      },
      {
        id: 'quickbars',
        get label() {
          return t('settingsNav.subTabQuickbars');
        },
        legacyTab: 'Appearance',
      },
      {
        id: 'language',
        get label() {
          return t('settingsNav.subTabLanguage');
        },
        legacyTab: 'Shortcuts',
      },
    ],
  },
  {
    id: 'notifications',
    get label() {
      return t('settingsNav.hubNotifications');
    },
    englishLabel: 'Notifications',
    hotkey: '3',
    slug: 'notifications',
    defaultTab: 'Notifications',
    defaultSubTab: 'matrix',
    icon: BellIcon,
    subTabs: [
      {
        id: 'delivery',
        get label() {
          return t('settingsNav.subTabDelivery');
        },
        legacyTab: 'Notifications',
      },
      {
        id: 'matrix',
        get label() {
          return t('settingsNav.subTabMatrix');
        },
        legacyTab: 'Notifications',
      },
      {
        id: 'muted',
        get label() {
          return t('settingsNav.subTabMuted');
        },
        legacyTab: 'Notifications',
      },
    ],
  },
  {
    id: 'billing',
    get label() {
      return t('settingsNav.hubBilling');
    },
    englishLabel: 'Billing & Usage',
    hotkey: '4',
    slug: 'billing',
    defaultTab: 'Billing',
    defaultSubTab: 'plan',
    icon: CreditCardIcon,
    subTabs: [
      {
        id: 'plan',
        get label() {
          return t('settingsNav.subTabPlan');
        },
        legacyTab: 'Billing',
      },
      {
        id: 'usage',
        get label() {
          return t('settingsNav.subTabUsage');
        },
        legacyTab: 'Usage',
      },
      {
        id: 'breakdown',
        get label() {
          return t('settingsNav.subTabBreakdown');
        },
        legacyTab: 'Billing',
      },
    ],
  },
  {
    id: 'team',
    get label() {
      return t('settingsNav.hubTeam');
    },
    englishLabel: 'Team & Workspace',
    hotkey: '5',
    slug: 'team',
    defaultTab: 'Team Members',
    defaultSubTab: 'members',
    icon: UsersThreeIcon,
    subTabs: [
      {
        id: 'general',
        get label() {
          return t('settingsNav.subTabGeneral');
        },
        legacyTab: 'Team',
      },
      {
        id: 'members',
        get label() {
          return t('settingsNav.subTabMembers');
        },
        legacyTab: 'Team Members',
      },
      {
        id: 'tags',
        get label() {
          return t('settingsNav.subTabTags');
        },
        legacyTab: 'Tags',
      },
      {
        id: 'tasks',
        get label() {
          return t('settingsNav.subTabTasks');
        },
        legacyTab: 'Tasks',
      },
      {
        id: 'feed',
        get label() {
          return t('settingsNav.subTabFeed');
        },
        legacyTab: 'Team',
      },
    ],
  },
  {
    id: 'communications',
    get label() {
      return t('settingsNav.hubCommunications');
    },
    englishLabel: 'Email, Calendar & CRM',
    hotkey: '6',
    slug: 'communications',
    defaultTab: 'Email',
    defaultSubTab: 'accounts',
    icon: TrayIcon,
    subTabs: [
      {
        id: 'accounts',
        get label() {
          return t('settingsNav.subTabAccounts');
        },
        legacyTab: 'Email',
      },
      {
        id: 'mail',
        get label() {
          return t('settingsNav.subTabMail');
        },
        legacyTab: 'Email',
      },
      {
        id: 'rox-mail',
        get label() {
          return t('settingsNav.subTabRoxMail');
        },
        legacyTab: 'Email',
      },
      {
        id: 'calendar',
        get label() {
          return t('settingsNav.subTabCalendar');
        },
        legacyTab: 'Calendar',
      },
      {
        id: 'calls',
        get label() {
          return t('settingsNav.subTabCalls');
        },
        legacyTab: 'Calls',
      },
      {
        id: 'contacts',
        get label() {
          return t('settingsNav.subTabContacts');
        },
        legacyTab: 'Contacts',
      },
      {
        id: 'crm',
        get label() {
          return t('settingsNav.subTabCrm');
        },
        legacyTab: 'CRM',
      },
    ],
  },
  {
    id: 'ai',
    get label() {
      return t('settingsNav.hubAi');
    },
    englishLabel: 'AI Studio',
    hotkey: '7',
    slug: 'ai',
    defaultTab: 'Agents',
    defaultSubTab: 'agents',
    icon: AgentIcon,
    subTabs: [
      {
        id: 'agents',
        get label() {
          return t('settingsNav.subTabAgents');
        },
        legacyTab: 'Agents',
      },
      {
        id: 'machines',
        get label() {
          return t('settingsNav.subTabMachines');
        },
        legacyTab: 'Harness',
        showBadge: 'machines',
      },
      {
        id: 'providers',
        get label() {
          return t('settingsNav.subTabProviders');
        },
        legacyTab: 'Harness',
      },
      {
        id: 'routines',
        get label() {
          return t('settingsNav.subTabRoutines');
        },
        legacyTab: 'Routines',
      },
    ],
  },
  {
    id: 'integrations',
    get label() {
      return t('settingsNav.hubIntegrations');
    },
    englishLabel: 'Integrations & Dev',
    hotkey: '8',
    slug: 'integrations',
    defaultTab: 'Connected',
    defaultSubTab: 'catalog',
    icon: PlugIcon,
    subTabs: [
      {
        id: 'catalog',
        get label() {
          return t('settingsNav.subTabCatalog');
        },
        legacyTab: 'Connected',
      },
      {
        id: 'extensions',
        get label() {
          return t('settingsNav.subTabExtensions');
        },
        legacyTab: 'Extensions',
      },
      {
        id: 'mcp',
        get label() {
          return t('settingsNav.subTabMcp');
        },
        legacyTab: 'Agent',
      },
      {
        id: 'keys',
        get label() {
          return t('settingsNav.subTabKeys');
        },
        legacyTab: 'API Keys',
      },
      {
        id: 'bots',
        get label() {
          return t('settingsNav.subTabBots');
        },
        legacyTab: 'Bots',
      },
    ],
  },
];

const HUB_BY_ID = new Map<Exclude<SettingsHubId, 'admin'>, SettingsHubItem>(
  SETTINGS_HUB_ITEMS.map((item) => [item.id, item])
);

const LEGACY_TAB_TO_HUB_TARGET: Record<
  SettingsTab,
  { hub: SettingsHubId; subTab: string }
> = {
  'Rox Overview': { hub: 'account', subTab: 'overview' },
  Account: { hub: 'account', subTab: 'profile' },
  'Profile & Privacy': { hub: 'account', subTab: 'privacy' },
  'Security & Devices': { hub: 'account', subTab: 'security' },
  'Drive Storage': { hub: 'account', subTab: 'storage' },
  'Account Managers': { hub: 'account', subTab: 'security' },
  Downloads: { hub: 'account', subTab: 'apps' },
  'Native App': { hub: 'account', subTab: 'apps' },
  Mobile: { hub: 'account', subTab: 'apps' },
  Appearance: { hub: 'appearance', subTab: 'themes' },
  Shortcuts: { hub: 'appearance', subTab: 'language' },
  Notifications: { hub: 'notifications', subTab: 'matrix' },
  Inbox: { hub: 'notifications', subTab: 'delivery' },
  Billing: { hub: 'billing', subTab: 'plan' },
  Subscription: { hub: 'billing', subTab: 'plan' },
  Usage: { hub: 'billing', subTab: 'usage' },
  'Inference Usage': { hub: 'billing', subTab: 'usage' },
  Team: { hub: 'team', subTab: 'general' },
  Organization: { hub: 'team', subTab: 'general' },
  'Team Workspace': { hub: 'team', subTab: 'general' },
  'Team Members': { hub: 'team', subTab: 'members' },
  Tags: { hub: 'team', subTab: 'tags' },
  Tasks: { hub: 'team', subTab: 'tasks' },
  Email: { hub: 'communications', subTab: 'accounts' },
  Calendar: { hub: 'communications', subTab: 'calendar' },
  Calls: { hub: 'communications', subTab: 'calls' },
  Contacts: { hub: 'communications', subTab: 'contacts' },
  CRM: { hub: 'communications', subTab: 'crm' },
  Agents: { hub: 'ai', subTab: 'agents' },
  'AI Memory': { hub: 'ai', subTab: 'agents' },
  Harness: { hub: 'ai', subTab: 'machines' },
  Routines: { hub: 'ai', subTab: 'routines' },
  Connected: { hub: 'integrations', subTab: 'catalog' },
  Extensions: { hub: 'integrations', subTab: 'extensions' },
  GitHub: { hub: 'integrations', subTab: 'catalog' },
  Agent: { hub: 'integrations', subTab: 'mcp' },
  'API Keys': { hub: 'integrations', subTab: 'keys' },
  'Inference Keys': { hub: 'integrations', subTab: 'keys' },
  Bots: { hub: 'integrations', subTab: 'bots' },
  Admin: { hub: 'admin', subTab: 'debug' },
};

/** Resolve any legacy `SettingsTab` (and optional `?tab=` query param) to its Variant C hub + subTab. */
export function resolveHubTarget(
  tab: SettingsTab,
  explicitSubTab?: string | null
): { hub: SettingsHubId; subTab: string } {
  const base = LEGACY_TAB_TO_HUB_TARGET[tab] ?? {
    hub: 'account' as const,
    subTab: 'profile',
  };
  if (explicitSubTab && base.hub !== 'admin') {
    const hubItem = HUB_BY_ID.get(base.hub);
    if (hubItem?.subTabs.some((s) => s.id === explicitSubTab)) {
      return { hub: base.hub, subTab: explicitSubTab };
    }
  }
  return base;
}

/**
 * Where choosing a hub's sub-tab navigates: the page's own path, with the
 * sub-tab in the pane's search. The path alone can't tell apart sub-tabs that
 * share a page, nor a page shown inside another page's hub.
 */
export function settingsHubDestination(
  hub: SettingsHubId,
  tab: SettingsTab,
  subTab: string
): { to: string; search: Record<string, Record<string, string[]>> } {
  return {
    to: `/settings/${settingsTabToSlug(tab)}`,
    search:
      hub === 'admin'
        ? {}
        : { [settingsHubSearch.namespace]: { hub: [hub], tab: [subTab] } },
  };
}

/** The hub and sub-tab to show for a page and what its pane's search names. */
export function resolveHubSearch(
  tab: SettingsTab,
  search: { hub: string; tab: string },
  /** `?tab=` of links made before the sub-tab was kept in the pane. */
  legacySubTab?: string
): { hub: SettingsHubId; subTab: string } {
  const named = SETTINGS_HUB_ITEMS.find((item) => item.id === search.hub);
  if (named?.subTabs.some((subTab) => subTab.id === search.tab))
    return { hub: named.id, subTab: search.tab };
  return resolveHubTarget(tab, search.tab || legacySubTab);
}

/** Resolve a settings search result directly to the hub + subTab that mounts its target control. */
export function resolveSearchResultTarget(result: {
  tab: SettingsTab;
  target?: string;
}): { hub: SettingsHubId; subTab: string } {
  const target = result.target;
  switch (result.tab) {
    case 'Email':
      return target === 'display-options' || target === 'signatures'
        ? { hub: 'communications', subTab: 'mail' }
        : { hub: 'communications', subTab: 'accounts' };
    case 'Calendar':
      return target === 'next-meeting-countdown'
        ? { hub: 'appearance', subTab: 'navigation' }
        : { hub: 'communications', subTab: 'calendar' };
    case 'Appearance':
      if (target === 'language')
        return { hub: 'appearance', subTab: 'language' };
      if (target === 'navigation')
        return { hub: 'appearance', subTab: 'navigation' };
      if (target === 'quick-bars')
        return { hub: 'appearance', subTab: 'quickbars' };
      return { hub: 'appearance', subTab: 'themes' };
    case 'Notifications':
      if (
        target === 'delivery' ||
        target === 'email-digest' ||
        target === 'quiet-hours'
      ) {
        return { hub: 'notifications', subTab: 'delivery' };
      }
      if (target === 'snoozed-items' || target === 'muted-items') {
        return { hub: 'notifications', subTab: 'muted' };
      }
      return { hub: 'notifications', subTab: 'matrix' };
    case 'Billing':
      return target === 'ai-usage'
        ? { hub: 'billing', subTab: 'usage' }
        : { hub: 'billing', subTab: 'plan' };
    case 'Harness':
      return target === 'codex-cloud' || target === 'cursor'
        ? { hub: 'ai', subTab: 'providers' }
        : { hub: 'ai', subTab: 'machines' };
    case 'Team':
      return target === 'rox-feed' || target === 'scheduling'
        ? { hub: 'team', subTab: 'feed' }
        : { hub: 'team', subTab: 'general' };
    default:
      return resolveHubTarget(result.tab);
  }
}

/** Map a Variant C hub + subTab back to its representative legacy `SettingsTab` for URL sync. */
export function hubSubTabToLegacyTab(
  hub: SettingsHubId,
  subTab: string
): SettingsTab {
  if (hub === 'admin') return 'Admin';
  const item = HUB_BY_ID.get(hub);
  if (!item) return 'Account';
  return (
    item.subTabs.find((s) => s.id === subTab)?.legacyTab ?? item.defaultTab
  );
}

export function getHubItem(hub: SettingsHubId): SettingsHubItem | undefined {
  if (hub === 'admin') return undefined;
  return HUB_BY_ID.get(hub);
}

export function getVisibleSubTabs(
  hub: SettingsHubId,
  options: {
    isMobile?: boolean;
    isNativeMobile?: boolean;
    hasApps?: boolean;
    isTouch?: boolean;
  } = {}
): readonly SettingsHubSubTab[] {
  const item = getHubItem(hub);
  if (!item) return [];
  const filtered = item.subTabs.filter((subTab) => {
    if (hub === 'account' && subTab.id === 'apps' && options.hasApps === false)
      return false;
    if (hub === 'integrations' && subTab.id === 'keys' && options.isMobile) {
      return false;
    }
    if (
      hub === 'integrations' &&
      subTab.id === 'mcp' &&
      options.isNativeMobile
    ) {
      return false;
    }
    return true;
  });
  if (hub === 'appearance' && options.isTouch) {
    return filtered.map((subTab) =>
      subTab.id === 'language'
        ? {
            ...subTab,
            get label() {
              return t('settingsNav.subTabLanguageTouch');
            },
          }
        : subTab
    );
  }
  return filtered;
}

/** Human-friendly label for a Variant C hub in desktop & mobile chrome. */
export function getHubLabel(hub: SettingsHubId): string {
  if (hub === 'admin') return t('settingsNav.hubAdmin');
  return HUB_BY_ID.get(hub)?.label ?? t('settingsNav.settings');
}
