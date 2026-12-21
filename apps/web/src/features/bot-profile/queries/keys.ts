import { createQueryKeys } from '@lukemorales/query-key-factory';

export const botProfileKeys = createQueryKeys('bot-profile', {
  memory: (botId: string) => ({ queryKey: [botId] }),
  skills: (search: string) => ({ queryKey: [search] }),
  skillSwitches: (botId: string) => ({ queryKey: [botId] }),
  modes: (botId: string) => ({ queryKey: [botId] }),
  grants: (botId: string) => ({ queryKey: [botId] }),
  requests: (botId: string) => ({ queryKey: [botId] }),
  externalActions: (botId: string) => ({ queryKey: [botId] }),
});
