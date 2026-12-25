import {
  createMutationKeys,
  createQueryKeys,
} from '@lukemorales/query-key-factory';

export const mailImportKeys = createQueryKeys('mail-import', {
  historyPages: (userId: string, session: number) => ({
    queryKey: [userId, session],
  }),
  job: (userId: string, session: number, id: string) => ({
    queryKey: [userId, session, id],
  }),
});

export const mailImportMutationKeys = createMutationKeys('mail-import', {
  write: (
    userId: string,
    session: number,
    operation: 'create' | 'control' | 'upload' | 'rollback'
  ) => ({
    mutationKey: [userId, session, operation],
  }),
});
