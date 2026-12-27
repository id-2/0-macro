/**
 * The profile's tabs, left to right. A new tab is added here and in
 * `views/shared/tabs.ts`, which names and renders each one.
 */
export const BOT_PROFILE_TABS = [
  'activity',
  'schedule',
  'memory',
  'connections',
  'spend',
  'settings',
] as const;
export type BotProfileTab = (typeof BOT_PROFILE_TABS)[number];

export const DEFAULT_BOT_PROFILE_TAB: BotProfileTab = 'activity';

export const BOT_PROFILE_ROUTE_ID = 'view-bot-profile';
export const BOT_PROFILE_VIEW_ID = 'bot-profile';

export function parseBotProfileTab(value: unknown): BotProfileTab {
  return (
    BOT_PROFILE_TABS.find((tab) => tab === value) ?? DEFAULT_BOT_PROFILE_TAB
  );
}

/** Path of one tab of a bot's profile. */
export function botProfilePath(botId: string, tab: BotProfileTab): string {
  return `/bots/${encodeURIComponent(botId)}/${tab}`;
}

/** The profile as split content, for opening it outside the router's hooks. */
export function botProfileContent(
  botId: string,
  tab: BotProfileTab = DEFAULT_BOT_PROFILE_TAB
) {
  return {
    type: 'component' as const,
    id: BOT_PROFILE_VIEW_ID,
    params: { botId, tab },
  };
}
