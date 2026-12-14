import { createQueryKeys } from '@lukemorales/query-key-factory';

export const mailImportKeys = createQueryKeys('mail-import', {
  history: (userId: string, session: number) => ({
    queryKey: [userId, session],
  }),
});
