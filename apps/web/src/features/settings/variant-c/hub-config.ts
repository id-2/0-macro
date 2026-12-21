import type { SettingsTab } from '@core/constant/SettingsState';
import BellIcon from '@icon/system/regular/bell-simple.svg';
import CreditCardIcon from '@icon/system/regular/credit-card.svg';
import PlugIcon from '@icon/system/regular/plug.svg';
import AgentIcon from '@icon/system/regular/sparkle.svg';
import SwatchesIcon from '@icon/system/regular/swatches.svg';
import TrayIcon from '@icon/system/regular/tray.svg';
import UserIcon from '@icon/system/regular/user.svg';
import UsersThreeIcon from '@icon/system/regular/users-three.svg';
import type { Component } from 'solid-js';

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
  label: string;
  legacyTab: SettingsTab;
  showBadge?: 'machines';
};

export type SettingsHubItem = {
  id: Exclude<SettingsHubId, 'admin'>;
  label: string;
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
    label: 'Аккаунт и доступ',
    englishLabel: 'Account & Access',
    hotkey: '1',
    slug: 'account',
    defaultTab: 'Account',
    defaultSubTab: 'profile',
    icon: UserIcon,
    subTabs: [
      { id: 'profile', label: 'Профиль', legacyTab: 'Account' },
      {
        id: 'security',
        label: 'Безопасность и доступ',
        legacyTab: 'Account Managers',
      },
      {
        id: 'apps',
        label: 'Приложения и обновления',
        legacyTab: 'Desktop App',
      },
    ],
  },
  {
    id: 'appearance',
    label: 'Внешний вид и навигация',
    englishLabel: 'Appearance & Navigation',
    hotkey: '2',
    slug: 'appearance',
    defaultTab: 'Appearance',
    defaultSubTab: 'themes',
    icon: SwatchesIcon,
    subTabs: [
      { id: 'themes', label: 'Темы и стиль (56)', legacyTab: 'Appearance' },
      {
        id: 'navigation',
        label: 'Навигация и рельс',
        legacyTab: 'Appearance',
      },
      {
        id: 'quickbars',
        label: 'Быстрые панели (16)',
        legacyTab: 'Appearance',
      },
      { id: 'language', label: 'Язык и клавиши', legacyTab: 'Shortcuts' },
    ],
  },
  {
    id: 'notifications',
    label: 'Уведомления',
    englishLabel: 'Notifications',
    hotkey: '3',
    slug: 'notifications',
    defaultTab: 'Notifications',
    defaultSubTab: 'matrix',
    icon: BellIcon,
    subTabs: [
      {
        id: 'delivery',
        label: 'Доставка и тихие часы',
        legacyTab: 'Notifications',
      },
      {
        id: 'matrix',
        label: 'Матрица событий и звуков',
        legacyTab: 'Notifications',
      },
      {
        id: 'muted',
        label: 'Отложенные и mute',
        legacyTab: 'Notifications',
      },
    ],
  },
  {
    id: 'billing',
    label: 'Тариф, лимиты и оплата',
    englishLabel: 'Billing & Usage',
    hotkey: '4',
    slug: 'billing',
    defaultTab: 'Billing',
    defaultSubTab: 'plan',
    icon: CreditCardIcon,
    subTabs: [
      { id: 'plan', label: 'Подписка и апгрейд', legacyTab: 'Billing' },
      { id: 'usage', label: 'AI-лимиты и кредиты', legacyTab: 'Usage' },
      {
        id: 'breakdown',
        label: 'Детализация и компьютеры',
        legacyTab: 'Billing',
      },
    ],
  },
  {
    id: 'team',
    label: 'Команда и пространство',
    englishLabel: 'Team & Workspace',
    hotkey: '5',
    slug: 'team',
    defaultTab: 'Team',
    defaultSubTab: 'members',
    icon: UsersThreeIcon,
    subTabs: [
      { id: 'general', label: 'Общие и политики', legacyTab: 'Team' },
      {
        id: 'members',
        label: 'Участники и приглашения',
        legacyTab: 'Team Members',
      },
      { id: 'tags', label: 'Теги', legacyTab: 'Tags' },
      { id: 'feed', label: 'Лента Rox и запись', legacyTab: 'Team' },
    ],
  },
  {
    id: 'communications',
    label: 'Почта, календарь и CRM',
    englishLabel: 'Email, Calendar & CRM',
    hotkey: '6',
    slug: 'communications',
    defaultTab: 'Email',
    defaultSubTab: 'accounts',
    icon: TrayIcon,
    subTabs: [
      { id: 'accounts', label: 'Аккаунты', legacyTab: 'Email' },
      { id: 'mail', label: 'Почта и подписи', legacyTab: 'Email' },
      { id: 'rox-mail', label: 'Ящик Rox', legacyTab: 'Email' },
      { id: 'calendar', label: 'Календарь', legacyTab: 'Calendar' },
      { id: 'crm', label: 'CRM и исключения', legacyTab: 'CRM' },
    ],
  },
  {
    id: 'ai',
    label: 'AI-студия',
    englishLabel: 'AI Studio',
    hotkey: '7',
    slug: 'ai',
    defaultTab: 'Agents',
    defaultSubTab: 'agents',
    icon: AgentIcon,
    subTabs: [
      { id: 'agents', label: 'Агенты и коллеги', legacyTab: 'Agents' },
      {
        id: 'machines',
        label: 'Машины и компьютеры',
        legacyTab: 'Harness',
        showBadge: 'machines',
      },
      {
        id: 'providers',
        label: 'Провайдеры (Cursor / Codex)',
        legacyTab: 'Harness',
      },
      { id: 'routines', label: 'Рутины и кодинг', legacyTab: 'Routines' },
    ],
  },
  {
    id: 'integrations',
    label: 'Интеграции и Dev',
    englishLabel: 'Integrations & Dev',
    hotkey: '8',
    slug: 'integrations',
    defaultTab: 'Connected',
    defaultSubTab: 'catalog',
    icon: PlugIcon,
    subTabs: [
      { id: 'catalog', label: 'Каталог интеграций', legacyTab: 'Connected' },
      { id: 'mcp', label: 'Сервер MCP Rox', legacyTab: 'Agent' },
      { id: 'keys', label: 'Ключи API', legacyTab: 'API Keys' },
      { id: 'bots', label: 'Вебхук-боты', legacyTab: 'Bots' },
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
  Account: { hub: 'account', subTab: 'profile' },
  'Account Managers': { hub: 'account', subTab: 'security' },
  'Desktop App': { hub: 'account', subTab: 'apps' },
  'Mobile App': { hub: 'account', subTab: 'apps' },
  Mobile: { hub: 'account', subTab: 'apps' },
  Appearance: { hub: 'appearance', subTab: 'themes' },
  Shortcuts: { hub: 'appearance', subTab: 'language' },
  Notifications: { hub: 'notifications', subTab: 'matrix' },
  Inbox: { hub: 'notifications', subTab: 'delivery' },
  Billing: { hub: 'billing', subTab: 'plan' },
  Subscription: { hub: 'billing', subTab: 'plan' },
  Usage: { hub: 'billing', subTab: 'usage' },
  Team: { hub: 'team', subTab: 'general' },
  Organization: { hub: 'team', subTab: 'general' },
  'Team Members': { hub: 'team', subTab: 'members' },
  Tags: { hub: 'team', subTab: 'tags' },
  Email: { hub: 'communications', subTab: 'mail' },
  Calendar: { hub: 'communications', subTab: 'calendar' },
  CRM: { hub: 'communications', subTab: 'crm' },
  Agents: { hub: 'ai', subTab: 'agents' },
  'AI Memory': { hub: 'ai', subTab: 'agents' },
  Harness: { hub: 'ai', subTab: 'machines' },
  Routines: { hub: 'ai', subTab: 'routines' },
  Connected: { hub: 'integrations', subTab: 'catalog' },
  GitHub: { hub: 'integrations', subTab: 'catalog' },
  Agent: { hub: 'integrations', subTab: 'mcp' },
  'API Keys': { hub: 'integrations', subTab: 'keys' },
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
  options: { isMobile?: boolean; isNativeMobile?: boolean } = {}
): readonly SettingsHubSubTab[] {
  const item = getHubItem(hub);
  if (!item) return [];
  return item.subTabs.filter((subTab) => {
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
}

/** Human-friendly label for a Variant C hub in desktop & mobile chrome. */
export function getHubLabel(hub: SettingsHubId): string {
  if (hub === 'admin') return 'Отладка';
  return HUB_BY_ID.get(hub)?.label ?? 'Настройки';
}
