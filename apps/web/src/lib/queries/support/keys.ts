import { createQueryKeys } from '@lukemorales/query-key-factory';

export const supportKeys = createQueryKeys('support', {
  viewer: (userId: string) => [userId],
  channels: (userId: string) => [userId],
  participants: (userId: string, channelId: string) => [userId, channelId],
  timeline: (userId: string, channelId: string) => [userId, channelId],
  thread: (userId: string, channelId: string, rootId: string) => [
    userId,
    channelId,
    rootId,
  ],
});
