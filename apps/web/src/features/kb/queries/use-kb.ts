import { throwOnErr } from '@core/util/result';
import { useQueryAccount } from '@queries/auth/use-query-account';
import { queryClient } from '@queries/client';
import { storageServiceClient } from '@service-storage/client';
import type { CreateKbDatabaseCommand } from '@service-storage/generated/schemas/createKbDatabaseCommand';
import type { CreateKbGroupCommand } from '@service-storage/generated/schemas/createKbGroupCommand';
import type { CreateKbRecordCommand } from '@service-storage/generated/schemas/createKbRecordCommand';
import type { KbBootstrapResponse } from '@service-storage/generated/schemas/kbBootstrapResponse';
import type { KbRecordDetail } from '@service-storage/generated/schemas/kbRecordDetail';
import type { KbSearchResult } from '@service-storage/generated/schemas/kbSearchResult';
import type { KbSortField } from '@service-storage/generated/schemas/kbSortField';
import type { UpdateKbRecordCommand } from '@service-storage/generated/schemas/updateKbRecordCommand';
import type { UpdateKbRecordTagsCommand } from '@service-storage/generated/schemas/updateKbRecordTagsCommand';
import type {
  CreateKbSmartGroupPayload,
  KbSearchPayload,
  KbSortDirection,
  UpdateKbSmartGroupPayload,
} from '@service-storage/kb';
import { queryOptions, useMutation, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';

/** Execute a KB search query from feature queries or command palette. */
export function searchKbRecords(
  body: KbSearchPayload,
  signal?: AbortSignal
): Promise<KbSearchResult> {
  return throwOnErr(() => storageServiceClient.kb.search(body, signal));
}

export type KbScope =
  | { kind: 'inbox' }
  | { kind: 'database'; databaseId: string }
  | { kind: 'group'; groupId: string; databaseId: string }
  | { kind: 'smartGroup'; smartGroupId: string }
  | { kind: 'tag'; tagName: string };

export const kbKeys = {
  all: ['kb'] as const,
  bootstrap: (accountId: string | undefined) =>
    ['kb', 'bootstrap', accountId] as const,
  records: (
    accountId: string | undefined,
    params: {
      scope: KbScope;
      query: string;
      sort: KbSortField;
      sortDirection: KbSortDirection;
    }
  ) => ['kb', 'records', accountId, params] as const,
  detail: (accountId: string | undefined, recordId: string | undefined) =>
    ['kb', 'detail', accountId, recordId] as const,
};

function invalidateKbAll() {
  return queryClient.invalidateQueries({ queryKey: kbKeys.all });
}

function kbBootstrapQueryOptions(
  accountId: string | undefined,
  enabled: boolean
) {
  return queryOptions<KbBootstrapResponse>({
    queryKey: kbKeys.bootstrap(accountId),
    enabled: enabled && Boolean(accountId),
    queryFn: ({ signal }) =>
      throwOnErr(() => storageServiceClient.kb.bootstrap(signal)),
    staleTime: 15_000,
  });
}

export function useKbBootstrapQuery(enabled: Accessor<boolean> = () => true) {
  const account = useQueryAccount();
  return useQuery<KbBootstrapResponse>(() =>
    kbBootstrapQueryOptions(account()?.userId, enabled())
  );
}

function kbRecordsQueryOptions(
  accountId: string | undefined,
  scope: KbScope,
  query: string,
  sort: KbSortField,
  sortDirection: KbSortDirection,
  enabled: boolean
) {
  return queryOptions<KbSearchResult>({
    queryKey: kbKeys.records(accountId, {
      scope,
      query,
      sort,
      sortDirection,
    }),
    enabled: enabled && Boolean(accountId),
    queryFn: async ({ signal }): Promise<KbSearchResult> => {
      if (scope.kind === 'smartGroup' && query.length === 0) {
        const result = await throwOnErr(() =>
          storageServiceClient.kb.runSmartGroup(
            scope.smartGroupId,
            { limit: 100 },
            signal
          )
        );
        return {
          items: result.items,
          totalCount: result.totalCount,
          nextCursor: result.nextCursor ?? null,
        };
      }

      const searchBody: KbSearchPayload = {
        query: query || null,
        sort,
        sortDirection,
        limit: 50,
        inboxState: scope.kind === 'inbox' ? 'inbox' : null,
        databaseId:
          scope.kind === 'database' || scope.kind === 'group'
            ? scope.databaseId
            : null,
        groupId: scope.kind === 'group' ? scope.groupId : null,
        tagNames: scope.kind === 'tag' ? [scope.tagName] : undefined,
      };
      return await searchKbRecords(searchBody, signal);
    },
    staleTime: 5_000,
  });
}

export function useKbRecordsQuery(params: {
  scope: Accessor<KbScope>;
  query: Accessor<string>;
  sort: Accessor<KbSortField>;
  sortDirection: Accessor<KbSortDirection>;
  enabled?: Accessor<boolean>;
}) {
  const account = useQueryAccount();
  return useQuery<KbSearchResult>(() =>
    kbRecordsQueryOptions(
      account()?.userId,
      params.scope(),
      params.query().trim(),
      params.sort(),
      params.sortDirection(),
      params.enabled?.() ?? true
    )
  );
}

function kbRecordDetailQueryOptions(
  accountId: string | undefined,
  id: string | undefined
) {
  return queryOptions<KbRecordDetail>({
    queryKey: kbKeys.detail(accountId, id),
    enabled: Boolean(accountId) && Boolean(id),
    queryFn: ({ signal }) => {
      if (!id) throw new Error('Missing KB record id');
      return throwOnErr(() => storageServiceClient.kb.getRecord(id, signal));
    },
    staleTime: 10_000,
  });
}

export function useKbRecordDetailQuery(recordId: Accessor<string | undefined>) {
  const account = useQueryAccount();
  return useQuery<KbRecordDetail>(() =>
    kbRecordDetailQueryOptions(account()?.userId, recordId())
  );
}

export function useCreateKbDatabaseMutation() {
  return useMutation(() => ({
    mutationFn: (body: CreateKbDatabaseCommand) =>
      throwOnErr(() => storageServiceClient.kb.createDatabase(body)),
    onSuccess: invalidateKbAll,
  }));
}

export function useCreateKbGroupMutation() {
  return useMutation(() => ({
    mutationFn: (body: CreateKbGroupCommand) =>
      throwOnErr(() => storageServiceClient.kb.createGroup(body)),
    onSuccess: invalidateKbAll,
  }));
}

export function useCreateKbRecordMutation() {
  return useMutation(() => ({
    mutationFn: (body: CreateKbRecordCommand) =>
      throwOnErr(() => storageServiceClient.kb.createRecord(body)),
    onSuccess: invalidateKbAll,
  }));
}

export function useUpdateKbRecordMutation() {
  return useMutation(() => ({
    mutationFn: (args: { id: string; body: UpdateKbRecordCommand }) =>
      throwOnErr(() =>
        storageServiceClient.kb.updateRecord(args.id, args.body)
      ),
    onSuccess: invalidateKbAll,
  }));
}

export function useUpdateKbRecordTagsMutation() {
  return useMutation(() => ({
    mutationFn: (args: { id: string; body: UpdateKbRecordTagsCommand }) =>
      throwOnErr(() =>
        storageServiceClient.kb.updateRecordTags(args.id, args.body)
      ),
    onSuccess: invalidateKbAll,
  }));
}

export function useCreateKbSmartGroupMutation() {
  return useMutation(() => ({
    mutationFn: (body: CreateKbSmartGroupPayload) =>
      throwOnErr(() => storageServiceClient.kb.createSmartGroup(body)),
    onSuccess: invalidateKbAll,
  }));
}

export function useUpdateKbSmartGroupMutation() {
  return useMutation(() => ({
    mutationFn: (args: { id: string; body: UpdateKbSmartGroupPayload }) =>
      throwOnErr(() =>
        storageServiceClient.kb.updateSmartGroup(args.id, args.body)
      ),
    onSuccess: invalidateKbAll,
  }));
}

export function useDeleteKbSmartGroupMutation() {
  return useMutation(() => ({
    mutationFn: (id: string) =>
      throwOnErr(() => storageServiceClient.kb.deleteSmartGroup(id)),
    onSuccess: invalidateKbAll,
  }));
}
