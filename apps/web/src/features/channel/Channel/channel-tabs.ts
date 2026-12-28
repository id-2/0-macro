import { t } from '@app/lib/i18n';

export const CHANNEL_TAB_IDS = [
  'messages',
  'attachments',
  'calls',
  'participants',
  'call',
] as const;

export type ChannelTabId = (typeof CHANNEL_TAB_IDS)[number];

/** A tab's name in the interface language; read it where it is rendered. */
export function channelTabLabel(id: ChannelTabId): string {
  return t(`channelView.${id}`);
}

export const DEFAULT_CHANNEL_TAB: ChannelTabId = 'messages';
