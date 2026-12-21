import { t } from '@app/lib/i18n';
import type { Component } from 'solid-js';
import { ActivityTab } from '../../activity/activity-tab';
import { ConnectionsTab } from '../../connections/connections-tab';
import type { BotSource } from '../../context/bot-profile-context';
import type { ProfileBot } from '../../core/profile-bot';
import { BOT_PROFILE_TABS, type BotProfileTab } from '../../core/route';
import { MemoryTab } from '../../memory/memory-tab';
import type { Deletion, PauseControl } from '../../primitives/lifecycle';
import { SettingsTab } from '../../settings/settings-tab';

export type ProfileTabProps = {
  bot: ProfileBot;
  source: BotSource;
  pause: PauseControl;
  deletion: Deletion;
};

type ProfileTab = { label(): string; Content: Component<ProfileTabProps> };

/** What each tab is called and shows. */
export const PROFILE_TABS: Record<BotProfileTab, ProfileTab> = {
  activity: {
    label: () => t('botProfile.tabActivity'),
    Content: ActivityTab,
  },
  memory: { label: () => t('botProfile.tabMemory'), Content: MemoryTab },
  connections: {
    label: () => t('botProfile.tabConnections'),
    Content: ConnectionsTab,
  },
  settings: { label: () => t('botProfile.tabSettings'), Content: SettingsTab },
};

export function tabOptions() {
  return BOT_PROFILE_TABS.map((value) => ({
    value,
    label: PROFILE_TABS[value].label(),
  }));
}
