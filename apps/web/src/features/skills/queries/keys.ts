import { createQueryKeys } from '@lukemorales/query-key-factory';

export const skillsKeys = createQueryKeys('skills', {
  list: (accountId: string | undefined) => [accountId ?? 'anon'],
  detail: (accountId: string | undefined, skillId: string | undefined) => [
    accountId ?? 'anon',
    skillId ?? 'none',
  ],
  bindings: (
    accountId: string | undefined,
    targetKind?: string,
    targetId?: string
  ) => [accountId ?? 'anon', targetKind ?? 'all', targetId ?? 'all'],
});
