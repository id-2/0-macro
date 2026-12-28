import { createQueryKeys } from '@lukemorales/query-key-factory';

export const messengerBotsKeys = createQueryKeys('messenger-bots', {
  bots: (userId: string) => [userId],
  chats: (userId: string, provider: string) => [userId, provider],
});
