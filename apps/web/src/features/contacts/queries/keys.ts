import { createQueryKeys } from '@lukemorales/query-key-factory';

export const personalContactsKeys = createQueryKeys('personalContacts', {
  saved: (userId: string) => [userId],
  search: (userId: string, query: string) => [userId, query],
});
