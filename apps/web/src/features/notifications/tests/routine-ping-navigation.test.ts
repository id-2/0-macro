vi.mock('../notification-helpers', () => ({
  isChannelNotification: () => false,
}));
vi.mock('../notification-source', () => ({
  CHANNEL_EVENT_TYPES: [
    'channel_mention',
    'channel_message_send',
    'channel_message_reply',
    'document_mention',
  ],
}));
vi.mock('../notification-stacking', () => ({
  getMostRecentNotification: vi.fn(),
  stackNotifications: vi.fn(),
}));

import type { SplitManager } from '@components/app/split-layout/layoutManager';
import { expect, it, vi } from 'vitest';
import type { UnifiedNotification } from '../types';

vi.mock('@app/features/calendar-view/calendar-range', () => ({
  createCalendarRange: vi.fn(),
}));
vi.mock('@app/features/calendar-view/calendar-navigation', () => ({
  openCalendarView: vi.fn(),
}));
vi.mock('@block-channel/utils/link', () => ({
  channelFallbackNameState: () => undefined,
  getChannelParams: vi.fn(),
  navigateToChannelMessage: vi.fn(),
}));
vi.mock('@core/constant/allBlocks', () => ({
  itemToBlockName: (value: { fileType: string }) => value.fileType,
  isBlockAlias: (type: string) => type === 'task',
  resolveBlockAlias: (type: string) => (type === 'task' ? 'md' : type),
}));
vi.mock('@core/constant/featureFlags', () => ({
  isFeatureEnabled: vi.fn(),
  USE_MACRO_PR_SUMMARY_BLOCK: true,
}));
vi.mock('@core/mobile/isTouchDevice', () => ({
  isTouchDevice: () => false,
}));
vi.mock('@core/util/url', () => ({ openExternalUrl: vi.fn() }));
vi.mock('@queries/notification/user-notifications', () => ({
  getNotificationById: vi.fn(),
}));
vi.mock('@queries/reminders/reminders', () => ({ getReminderById: vi.fn() }));
vi.mock('../notification-resolvers', () => ({
  DefaultNotificationBlockNameResolver: vi.fn(),
}));

import { routineContent } from '@app/features/routines/routine-navigation';
import { openNotification } from '../notification-navigation';

vi.mock('@channel/queries/prefetch-channel-target', () => ({
  prefetchChannelTarget: vi.fn(async () => {}),
}));

function ping(entity_type: string) {
  const open = vi.fn(() => ({ status: 'opened' }));
  const layout = {
    getSplitByContent: () => undefined,
    openWithSplit: open,
    getOrchestrator: () => ({ getBlockHandle: async () => undefined }),
  };
  const notification = {
    entity_id: 'the-id',
    entity_type,
    notification_metadata: { tag: 'ping', content: { body: 'Look' } },
  } as UnifiedNotification;
  return {
    open,
    run: () =>
      openNotification(notification, layout as unknown as SplitManager),
  };
}

it('opens the automation that stopped', async () => {
  const { open, run } = ping('scheduled_action');
  expect((await run()).isOk()).toBe(true);
  expect(open).toHaveBeenCalledWith(
    routineContent('the-id'),
    expect.anything()
  );
});

it('opens the session whose bot waits for an approval', async () => {
  const { open, run } = ping('agent_session');
  expect((await run()).isOk()).toBe(true);
  expect(open).toHaveBeenCalledWith(
    { type: 'agent', id: 'the-id' },
    expect.anything()
  );
});
