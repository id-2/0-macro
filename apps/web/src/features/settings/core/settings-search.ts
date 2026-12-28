import { inEnglish, t } from '@app/lib/i18n';
import type { SettingsTab } from '@core/constant/SettingsState';
import type {
  SettingsTabGroup,
  SettingsTabItem,
} from '@core/constant/settingsTabsConfig';
import {
  AGENT_PINGS_EVENT_TYPE,
  NOTIFICATION_EVENT_GROUPS,
} from '../../notifications/notification-event-catalog';
import { settingsTarget } from './settings-target';

type Setting = {
  tab: SettingsTab;
  /** English, so it also identifies the setting in every language. */
  title: string;
  /** The title in the interface language, where it differs. */
  label?: () => string;
  target?: string;
  keywords: string;
  /** Listed only with `enable-macro-computers-v2` on. */
  macroComputers?: true;
  /** The notification event this setting toggles. */
  eventType?: string;
  /** Listed only with `enable-whatsapp-linked` on. */
  whatsappLinked?: true;
  /** Listed only while Settings › Calendar keeps a time zone. */
  calendarTimeZone?: true;
  /** Listed only while Settings › Calendar offers team sharing. */
  calendarTeamSharing?: true;
  /** Listed only with `enable-conversation-defaults` on. */
  conversationDefaults?: true;
  /** Listed only with `enable-custom-task-statuses` on. */
  customTaskStatuses?: true;
};
export type SettingsSearchResult = Setting & {
  id: string;
  page: SettingsTabItem;
  /** The nav group holding the page, so `General` reads as `Team · General`. */
  group: string;
};

// Read per search: event names follow the interface language.
const notificationEventSettings = (): Setting[] =>
  NOTIFICATION_EVENT_GROUPS.flatMap((group) =>
    group.events.map((event) => {
      const title = () => `${event.label} · ${group.label}`;
      return {
        tab: 'Notifications' as const,
        title: inEnglish(title),
        label: title,
        target: group.target,
        keywords: `${event.description} ${inEnglish(() => event.description)}`,
        macroComputers: event.macroComputers,
        eventType: event.type,
      };
    })
  );

// Targets are the visible SettingsSection/SettingsRow labels, not DOM selectors.
// Keep individual controls here so finding a setting doesn't require its page name.
const SETTINGS: Setting[] = [
  {
    tab: 'CRM',
    title: 'Default stages for new pipelines',
    label: () => t('settingsSearch.defaultStagesForNewPipelines'),
    target: 'Default stages for new pipelines',
    keywords: 'company deal pipeline reorder rename status sales',
  },
  {
    tab: 'CRM',
    title: 'Default currency',
    target: 'Default currency',
    keywords: 'deal deals money revenue amount value pipeline usd cad eur gbp',
  },
  {
    tab: 'CRM',
    title: 'Blocked domains',
    label: () => t('settingsSearch.blockedDomains'),
    target: 'Blocked domains',
    keywords: 'email sharing privacy exclude customers contacts companies team',
  },
  {
    tab: 'Shortcuts',
    title: 'Search and command menu shortcuts',
    label: () => t('settingsSearch.searchAndCommandMenuShortcuts'),
    target: 'Core',
    keywords: 'keyboard hotkeys find create settings chat',
  },
  {
    tab: 'Shortcuts',
    title: 'Split navigation shortcuts',
    label: () => t('settingsSearch.splitNavigationShortcuts'),
    target: 'Splits',
    keywords: 'keyboard hotkeys back forward panel close',
  },
  {
    tab: 'Shortcuts',
    title: 'List and email shortcuts',
    label: () => t('settingsSearch.listAndEmailShortcuts'),
    target: 'Unified List',
    keywords: 'keyboard hotkeys select read unread delete preview',
  },

  {
    tab: 'Email',
    title: 'Email accounts',
    label: () => t('settingsSearch.emailAccounts'),
    target: 'Accounts',
    keywords: 'gmail connect add inbox sync reconnect remove',
  },
  {
    tab: 'Email',
    title: 'Import mail',
    label: () => t('settingsSearch.importMail'),
    target: 'Import mail',
    keywords: 'eml archive transfer historical mail migration resume import',
  },
  {
    tab: 'Email',
    title: 'Email row style',
    label: () => t('settingsSearch.emailRowStyle'),
    target: 'Display options',
    keywords:
      'display options minimalist classic list rows unread bold divider checkbox density',
  },
  {
    tab: 'Email',
    title: 'Email thread order',
    target: 'Display options',
    keywords:
      'display options sort order messages oldest newest recent latest first reverse conversation',
  },
  {
    tab: 'Email',
    title: 'Mark email as read when opened',
    label: () => t('settingsSearch.markEmailAsReadWhen'),
    target: 'Behavior',
    keywords: 'read unread open click automatically manually mark seen',
  },
  {
    tab: 'Email',
    title: 'Email signatures',
    label: () => t('settingsSearch.emailSignatures'),
    target: 'Signatures',
    keywords: 'signature footer signoff formatting image replies forwards',
  },
  {
    tab: 'Calendar',
    title: 'Calendar accounts',
    label: () => t('settingsSearch.calendarAccounts'),
    target: 'Calendar accounts',
    keywords:
      'connect add another account google gmail personal turn off disconnect remove enable',
  },
  {
    tab: 'Calendar',
    title: 'Connected calendars',
    label: () => t('settingsSearch.connectedCalendars'),
    target: 'Connected calendars',
    keywords:
      'google gmail connect accounts visibility show hide color colour subcalendar subscription',
  },
  {
    tab: 'Calendar',
    title: 'Busy calendars',
    label: () => t('settingsSearch.busyCalendars'),
    target: 'Connected calendars',
    keywords: 'busy free availability booking block time',
  },
  {
    tab: 'Calendar',
    title: 'Your time zone',
    label: () => t('settingsSearch.yourTimeZone'),
    target: 'Your time zone',
    keywords: 'timezone default agents routines new events clock',
    calendarTimeZone: true,
  },
  {
    tab: 'Calendar',
    title: 'Ask when this device is in another time zone',
    label: () => t('settingsSearch.askWhenThisDeviceIs'),
    target: 'Ask when this device is in another time zone',
    keywords: 'timezone travel prompt switch update',
    calendarTimeZone: true,
  },
  {
    tab: 'Calendar',
    title: 'Next meeting countdown',
    label: () => t('settingsSearch.nextMeetingCountdown'),
    target: 'Next meeting countdown',
    keywords: 'sidebar badge upcoming meeting minutes now timer hide',
  },
  {
    tab: 'Calendar',
    title: 'Team sharing',
    label: () => t('settingsSearch.teamSharing'),
    target: 'Team sharing',
    keywords:
      'share with teammates colleagues busy blocks event details nothing time off out of office agents',
    calendarTeamSharing: true,
  },
  {
    tab: 'Agents',
    title: 'Defaults',
    label: () => t('settingsSearch.defaults'),
    target: 'Defaults',
    keywords:
      'default model agent new chat conversation coding session start with',
    conversationDefaults: true,
  },
  {
    tab: 'Agents',
    title: 'Team agents',
    label: () => t('settingsSearch.teamAgents'),
    target: 'Team agents',
    keywords: 'shared ai assistant configure',
  },
  {
    tab: 'Agents',
    title: 'Private agents',
    label: () => t('settingsSearch.privateAgents'),
    target: 'Private agents',
    keywords: 'personal ai assistant configure',
  },
  {
    tab: 'Harness',
    title: 'Agent machines and credentials',
    label: () => t('settingsSearch.agentMachinesAndCredentials'),
    keywords:
      'cursor harness runtime machine computer api key provider pairing daemon',
  },
  {
    tab: 'Harness',
    title: 'Run agents on this computer',
    keywords:
      'local runtime macrod this computer machine claude code codex desktop daemon',
  },
  {
    tab: 'Account',
    title: 'Profile picture',
    label: () => t('settingsSearch.profilePicture'),
    target: 'Profile',
    keywords: 'avatar photo image',
  },
  {
    tab: 'Account',
    title: 'Name and email address',
    label: () => t('settingsSearch.nameAndEmailAddress'),
    target: 'Profile',
    keywords: 'first last profile account',
  },
  {
    tab: 'Account',
    title: 'Delete account',
    label: () => t('settingsSearch.deleteAccount'),
    target: 'Delete account',
    keywords: 'remove close deletion',
  },
  {
    tab: 'Appearance',
    title: 'Color theme',
    label: () => t('settingsSearch.colorTheme'),
    target: 'Color Theme',
    keywords: 'dark light system mode custom colour',
  },
  {
    tab: 'Appearance',
    title: 'Monochrome icons',
    label: () => t('settingsSearch.monochromeIcons'),
    target: 'Monochrome icons',
    keywords: 'color colourful sidebar',
  },
  {
    tab: 'Appearance',
    title: 'Interface language',
    label: () => t('settingsSearch.interfaceLanguage'),
    target: 'Language',
    // The word for "language" in each interface language, so people can find
    // it in their own.
    keywords:
      'translate translation locale team personal sprache langue idioma lingua taal språk sprog kieli język язык 言語 언어 语言 語言 भाषा bahasa ngôn ngữ ภาษา',
  },
  {
    tab: 'Appearance',
    title: 'Show tooltips',
    label: () => t('settingsSearch.showTooltips'),
    target: 'Show tooltips',
    keywords: 'hover hints help',
  },
  {
    tab: 'Appearance',
    title: 'Navigation and sidebar rail',
    label: () => t('settingsSearch.navigationAndSidebarRail'),
    target: 'Navigation',
    keywords:
      'sidebar rail top left density order rune icons navigation навигация рельс',
  },
  {
    tab: 'Appearance',
    title: 'Section quick bars',
    label: () => t('settingsSearch.sectionQuickBars'),
    target: 'Quick bars',
    keywords: 'quickbar quick bar strip actions metrics быстрые панели',
  },
  {
    tab: 'Team',
    title: 'Rox news feed',
    label: () => t('settingsSearch.roxNewsFeed'),
    target: 'Rox feed',
    keywords: 'feed rss cards categories home news лента новости',
  },
  {
    tab: 'Team',
    title: 'Public scheduling',
    label: () => t('settingsSearch.publicScheduling'),
    target: 'Scheduling',
    keywords:
      'booking links availability public page запись встречи расписание',
  },
  {
    tab: 'Harness',
    title: 'Codex Cloud',
    target: 'Codex Cloud',
    keywords: 'openai chatgpt codex cloud sessions provider провайдер',
  },
  {
    tab: 'Notifications',
    title: 'Notification delivery',
    label: () => t('settingsSearch.notificationDelivery'),
    target: 'Delivery',
    keywords: 'push desktop browser mobile alerts permissions',
  },
  {
    tab: 'Notifications',
    title: 'Email digest',
    label: () => t('settingsSearch.emailDigest'),
    target: 'Email digest',
    keywords: 'summary notification daily mail',
  },
  {
    tab: 'Notifications',
    title: 'WhatsApp on mobile',
    label: () => t('settingsSearch.whatsappOnMobile'),
    target: 'WhatsApp on mobile',
    keywords: 'external whatsapp push phone mobile app alerts',
    whatsappLinked: true,
  },
  {
    tab: 'Notifications',
    title: 'Quiet hours',
    label: () => t('settingsSearch.quietHours'),
    target: 'Quiet hours',
    keywords: 'schedule do not disturb dnd silence mute night timezone',
  },
  {
    tab: 'Notifications',
    title: 'Snoozed items',
    label: () => t('settingsSearch.snoozedItems'),
    target: 'Snoozed items',
    keywords: 'pause resume notifications',
  },
  {
    tab: 'Notifications',
    title: 'Muted items',
    label: () => t('settingsSearch.mutedItems'),
    target: 'Muted items',
    keywords: 'unmute silence notifications',
  },
  {
    tab: 'Billing',
    title: 'Plan and payment',
    label: () => t('settingsSearch.planAndPayment'),
    target: 'Subscription',
    keywords: 'subscription invoice billing credit card cancel manage upgrade',
  },
  {
    tab: 'Billing',
    title: 'AI usage',
    label: () => t('settingsSearch.aiUsage'),
    target: 'AI usage',
    keywords: 'limits quota tokens credits consumption',
  },
  {
    tab: 'Team',
    title: 'Team name and URL',
    label: () => t('settingsSearch.teamNameAndUrl'),
    target: 'General',
    keywords: 'workspace slug rename',
  },
  {
    tab: 'Team Members',
    title: 'Invite people',
    label: () => t('settingsSearch.invitePeople'),
    keywords: 'invite add teammates coworkers colleagues email join team',
  },
  {
    tab: 'Team Members',
    title: 'Member roles',
    label: () => t('settingsSearch.memberRoles'),
    keywords: 'admin owner permissions remove users team',
  },
  {
    tab: 'Team Members',
    title: 'Pending invites',
    label: () => t('settingsSearch.pendingInvites'),
    target: 'Pending invites',
    keywords: 'invitations cancel resend copy link team',
  },
  {
    tab: 'Team Members',
    title: 'Auto-join on domain',
    label: () => t('settingsSearch.autoJoinOnDomain'),
    target: 'Auto-join on domain',
    keywords: 'email workspace membership automatic',
  },
  {
    tab: 'Team Members',
    title: 'Members can invite',
    label: () => t('settingsSearch.membersCanInvite'),
    target: 'Members can invite',
    keywords: 'permissions invitation',
  },
  {
    tab: 'Team',
    title: 'Allow account managers',
    target: 'Account managers',
    keywords: 'agent manager access revoke team admin',
  },
  {
    tab: 'Team',
    title: 'Default link sharing',
    label: () => t('settingsSearch.defaultLinkSharing'),
    target: 'Default link sharing',
    keywords: 'access public private permission',
  },
  {
    tab: 'Tasks',
    title: 'Task statuses',
    target: 'Task statuses',
    keywords: 'task workflow category status backlog completed canceled',
    customTaskStatuses: true,
  },
  {
    tab: 'Tasks',
    title: 'Prevent completing blocked tasks',
    label: () => t('settingsSearch.preventCompletingBlockedTasks'),
    target: 'Prevent completing blocked tasks',
    keywords: 'task depends blocking status completed',
  },
  {
    tab: 'Tags',
    title: 'Personal tags',
    label: () => t('settingsSearch.personalTags'),
    target: 'Personal',
    keywords: 'label organize category',
  },
  {
    tab: 'Tags',
    title: 'Team tags',
    label: () => t('settingsSearch.teamTags'),
    target: 'Team',
    keywords: 'shared label workspace category',
  },
  // Integrations rows are targeted by name.
  {
    tab: 'Connected',
    title: 'Gmail',
    target: 'Gmail',
    keywords: 'email google workspace inbox calendar connect account',
  },
  {
    tab: 'Connected',
    title: 'Outlook',
    target: 'Outlook',
    keywords: 'email microsoft 365 inbox calendar connect account',
  },
  {
    tab: 'Connected',
    title: 'GitHub',
    target: 'GitHub',
    keywords:
      'connect integration repository pull request code app install team',
  },
  {
    tab: 'Connected',
    title: 'When clicking a GitHub pull request',
    target: 'GitHub',
    keywords:
      'github pull request pr entity open macro native external browser link click',
  },
  {
    tab: 'Connected',
    title: 'Slack',
    target: 'Slack',
    keywords: 'chat messages channels agent tools mcp connect',
  },
  {
    tab: 'Connected',
    title: 'Import from Slack',
    label: () => t('settingsSearch.importFromSlack'),
    target: 'Slack',
    keywords: 'slack export channels messages history team',
  },
  {
    tab: 'Connected',
    title: 'Linear',
    target: 'Linear',
    keywords: 'issues tasks projects agent tools mcp connect import',
  },
  {
    tab: 'Connected',
    title: 'Notion',
    target: 'Notion',
    keywords: 'pages wikis docs agent tools mcp connect import',
  },
  {
    tab: 'Connected',
    title: 'Granola',
    target: 'Granola',
    keywords: 'meetings notes transcripts calls import',
  },
  {
    tab: 'Connected',
    title: 'Claude Code, Codex, and ChatGPT',
    label: () => t('settingsSearch.claudeCodeCodexAndChatgpt'),
    target: 'Claude Code, Codex, and ChatGPT',
    keywords: 'ai apps mcp ide setup',
  },
  {
    tab: 'Connected',
    title: 'Coding agents on your computer',
    label: () => t('settingsSearch.codingAgentsOnYourComputer'),
    target: 'Coding agents on your computer',
    keywords: 'local harness hermes openclaw desktop stream sessions',
  },
  {
    tab: 'Connected',
    title: 'Custom MCP server',
    label: () => t('settingsSearch.customMcpServer'),
    keywords: 'add mcp server url integration',
  },
  {
    tab: 'Connected',
    title: 'Agent apps and tools',
    label: () => t('settingsSearch.agentAppsAndTools'),
    keywords:
      'mcp integration connect external services catalog airtable trello jira asana google drive dropbox',
  },
  {
    tab: 'Agent',
    title: 'Connect to the Rox MCP server',
    label: () => t('settingsSearch.connectToTheRoxMcp'),
    keywords: 'claude chatgpt external client url setup',
  },
  {
    tab: 'API Keys',
    title: 'Create and revoke API keys',
    label: () => t('settingsSearch.createAndRevokeApiKeys'),
    keywords:
      'token secret developer authentication x-macro-user-api-key доступ к приложению',
  },
  {
    tab: 'Rox Overview',
    title: 'Account overview and setup status',
    label: () => t('settingsSearch.accountOverviewAndSetupStatus'),
    keywords:
      'overview handle passkey mailbox drive 1tb model key обзор личное',
  },
  {
    tab: 'Profile & Privacy',
    title: 'Public profile, DM policy, and indexing',
    label: () => t('settingsSearch.publicProfileDmPolicyAnd'),
    keywords:
      'profile privacy visibility noindex dm show_rox_email профиль приватность',
  },
  {
    tab: 'Security & Devices',
    title: 'Passkeys, active sessions, and recovery',
    label: () => t('settingsSearch.passkeysActiveSessionsAndRecovery'),
    keywords:
      'passkey webauthn sessions devices sign-in recovery вход устройства',
  },
  {
    tab: 'Drive Storage',
    title: 'Personal 1 TB drive and team storage contribution',
    label: () => t('settingsSearch.personal1TbDriveAnd'),
    keywords: 'drive storage 1tb quota contribution trash диск хранилище квота',
  },
  {
    tab: 'Inference Keys',
    title: 'Model API keys for https://api.rox.one/v1',
    label: () => t('settingsSearch.modelApiKeysFor'),
    keywords:
      'models inference bearer openai claim rotate revoke ключи моделей',
  },
  {
    tab: 'Inference Usage',
    title: 'Model token usage, latency, and export',
    label: () => t('settingsSearch.modelTokenUsageLatencyAnd'),
    keywords:
      'models inference usage spend tokens latency csv json расход моделей',
  },
  {
    tab: 'Team Workspace',
    title: 'Organization profile, join applications, and shared drive',
    label: () => t('settingsSearch.organizationProfileJoinApplicationsAnd'),
    keywords:
      'team organization handle invite applications shared drive deficit организация общий диск',
  },
  {
    tab: 'Contacts',
    title: 'Contacts directory, friends, requests, and private notes',
    label: () => t('settingsSearch.contactsDirectoryFriendsRequestsAnd'),
    keywords:
      'contacts friends requests following blocked handle notes контакты друзья заявки',
  },
  {
    tab: 'Account Managers',
    title: 'See and revoke the agents managing your account',
    label: () => t('settingsSearch.seeAndRevokeTheAgents'),
    keywords: 'agent manager access revoke',
  },
  {
    tab: 'Account Managers',
    title: 'Past access and activity',
    label: () => t('settingsSearch.pastAccess'),
    target: 'Past access',
    keywords: 'agent manager history log audit requests',
  },
  {
    tab: 'Downloads',
    title: 'Download the desktop app',
    label: () => t('settingsSearch.downloadTheDesktopApp'),
    target: 'Desktop app',
    keywords: 'download install mac macos linux computer latest release',
  },
  {
    tab: 'Downloads',
    title: 'Get the mobile app',
    label: () => t('settingsSearch.getTheMobileApp'),
    target: 'Mobile app',
    keywords: 'download phone ios android iphone qr code app store play',
  },
  {
    tab: 'Native App',
    title: 'Version and build',
    label: () => t('settingsSearch.versionAndBuild'),
    target: 'About',
    keywords: 'installed version build date bundle about',
  },
  {
    tab: 'Native App',
    title: 'App updates',
    label: () => t('settingsSearch.appUpdates'),
    target: 'Updates',
    keywords: 'update upgrade check download install restart',
  },
];

/**
 * Lowercased words with Latin accents stripped. Any script counts, so a label
 * in the interface language (German, Japanese, Hindi) is searchable too.
 */
function words(value: string): string[] {
  return (
    value
      .toLowerCase()
      .normalize('NFKD')
      .replace(/[\u0300-\u036f]/g, '')
      .match(/[\p{L}\p{M}\p{N}]+/gu) ?? []
  );
}

/** One insertion, deletion, substitution, or adjacent transposition. */
function isNearWord(a: string, b: string): boolean {
  if (a.length < 4 || Math.abs(a.length - b.length) > 1) return false;
  let i = 0;
  while (i < a.length && a[i] === b[i]) i++;
  if (a.length === b.length) {
    return (
      a.slice(i + 1) === b.slice(i + 1) ||
      (a[i] === b[i + 1] &&
        a[i + 1] === b[i] &&
        a.slice(i + 2) === b.slice(i + 2))
    );
  }
  return a.length > b.length
    ? a.slice(i + 1) === b.slice(i)
    : a.slice(i) === b.slice(i + 1);
}

function tokenScore(query: string, candidate: string): number {
  if (query === candidate) return 12;
  if (candidate.startsWith(query)) return 9;
  if (query.length >= 3 && candidate.includes(query)) return 6;
  if (
    isNearWord(query, candidate) ||
    (candidate.endsWith('s') && isNearWord(query, candidate.slice(0, -1)))
  )
    return 4;
  return 0;
}

/** Settings listed only when the option of the same name is not false. */
const GATED_SETTINGS = [
  'macroComputers',
  'whatsappLinked',
  'calendarTimeZone',
  'calendarTeamSharing',
  'conversationDefaults',
  'customTaskStatuses',
] as const;

export function searchSettings(
  groups: readonly SettingsTabGroup[],
  query: string,
  options: {
    /** Phones always show Minimalist rows and leave out the choice. */
    emailRowStyle?: boolean;
    outlook?: boolean;
    macroComputers?: boolean;
    /** The desktop app's Downloads page has no installers to find. */
    desktopDownload?: boolean;
    /** Whether search lists the Agent pings notification setting. */
    agentNotifications?: boolean;
    /** Whether search lists settings for linked WhatsApp. */
    whatsappLinked?: boolean;
    /** Whether Settings › Calendar keeps a time zone. */
    calendarTimeZone?: boolean;
    /** Whether Settings › Calendar offers team sharing. */
    calendarTeamSharing?: boolean;
    /** Whether Settings › Agents shows Defaults. */
    conversationDefaults?: boolean;
    /** Whether Settings › Tasks shows task statuses. */
    customTaskStatuses?: boolean;
  } = {}
): SettingsSearchResult[] {
  const tokens = words(query);
  if (!tokens.length) return [];
  const pages = groups.flatMap((group) =>
    group.items.map((page) => ({ page, group: group.label }))
  );
  const settings = [...SETTINGS, ...notificationEventSettings()];
  const entries = pages.flatMap(({ page, group }) => [
    {
      id: page.tab,
      tab: page.tab,
      title: page.label,
      keywords: page.keywords.join(' '),
      page,
      group,
    },
    ...settings
      .filter(
        (setting) =>
          setting.tab === page.tab &&
          (options.emailRowStyle !== false ||
            setting.title !== 'Email row style') &&
          (options.outlook !== false || setting.title !== 'Outlook') &&
          (options.desktopDownload !== false ||
            setting.title !== 'Download the desktop app') &&
          (options.agentNotifications !== false ||
            setting.eventType !== AGENT_PINGS_EVENT_TYPE) &&
          GATED_SETTINGS.every(
            (gate) => options[gate] !== false || !setting[gate]
          )
      )
      .map((setting) => ({
        ...setting,
        title: setting.label?.() ?? setting.title,
        // English searches keep working in any language.
        keywords: `${setting.title} ${setting.keywords}`,
        target: settingsTarget(setting.target),
        id: `${page.tab}:${setting.title}`,
        page,
        group,
      })),
  ]);
  return entries
    .map((entry) => {
      const titleWords = words(entry.title);
      // The English label keeps English searches working in any language.
      const otherWords = words(
        `${entry.keywords} ${entry.page.label} ${entry.page.englishLabel}`
      );
      const scores = tokens.map((token) =>
        Math.max(
          0,
          ...titleWords.map((word) => tokenScore(token, word) * 2),
          ...otherWords.map((word) => tokenScore(token, word))
        )
      );
      const score = scores.every(Boolean)
        ? scores.reduce((a, b) => a + b, 0)
        : 0;
      return { entry, score };
    })
    .filter(({ score }) => score > 0)
    .sort((a, b) => b.score - a.score)
    .map(({ entry }) => entry);
}
