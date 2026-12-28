import { createQueryKeys } from '@lukemorales/query-key-factory';
import type { KbSmartGroupPredicate } from '@service-storage/generated/schemas/kbSmartGroupPredicate';
import type { KbSortField } from '@service-storage/generated/schemas/kbSortField';
import type { KbSortDirection } from '@service-storage/kb';
import type { KbRecordType } from '../core/record-type';

export type KbScope =
  | { kind: 'inbox' }
  | { kind: 'database'; databaseId: string }
  | { kind: 'group'; groupId: string; databaseId: string }
  | { kind: 'smartGroup'; smartGroupId: string }
  | { kind: 'tag'; tagName: string };

export const kbKeys = createQueryKeys('kb', {
  bootstrap: (accountId: string | undefined) => [accountId],
  records: (
    accountId: string | undefined,
    params: {
      scope: KbScope;
      query: string;
      type: KbRecordType | undefined;
      sort: KbSortField | undefined;
      sortDirection: KbSortDirection | undefined;
      smartGroupPredicate: KbSmartGroupPredicate | null | undefined;
    }
  ) => [accountId, params],
  detail: (accountId: string | undefined, recordId: string | undefined) => [
    accountId,
    recordId,
  ],
  blob: (accountId: string | undefined, recordId: string | undefined) => [
    accountId,
    recordId,
  ],
  tags: (
    accountId: string | undefined,
    databaseId: string | null | undefined
  ) => [accountId, databaseId ?? 'all-databases'],
  smartRules: (
    accountId: string | undefined,
    databaseId: string | undefined
  ) => [accountId, databaseId],
});
