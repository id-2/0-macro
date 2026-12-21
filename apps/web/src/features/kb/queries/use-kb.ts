import { throwOnErr } from '@core/util/result';
import { useQueryAccount } from '@queries/auth/use-query-account';
import { queryClient } from '@queries/client';
import { storageServiceClient } from '@service-storage/client';
import type { CaptureKbSourceCommand } from '@service-storage/generated/schemas/captureKbSourceCommand';
import type { CreateKbDatabaseCommand } from '@service-storage/generated/schemas/createKbDatabaseCommand';
import type { CreateKbGroupCommand } from '@service-storage/generated/schemas/createKbGroupCommand';
import type { CreateKbRecordCommand } from '@service-storage/generated/schemas/createKbRecordCommand';
import type { KbBootstrapResponse } from '@service-storage/generated/schemas/kbBootstrapResponse';
import type { KbRecordDetail } from '@service-storage/generated/schemas/kbRecordDetail';
import type { KbSearchResult } from '@service-storage/generated/schemas/kbSearchResult';
import type { KbSmartGroupPredicate } from '@service-storage/generated/schemas/kbSmartGroupPredicate';
import type { KbSortField } from '@service-storage/generated/schemas/kbSortField';
import type { UpdateKbRecordCommand } from '@service-storage/generated/schemas/updateKbRecordCommand';
import type { UpdateKbRecordTagsCommand } from '@service-storage/generated/schemas/updateKbRecordTagsCommand';
import type {
  CreateKbSmartGroupPayload,
  KbSearchPayload,
  KbSortDirection,
  UpdateKbSmartGroupPayload,
} from '@service-storage/kb';
import {
  infiniteQueryOptions,
  queryOptions,
  useInfiniteQuery,
  useMutation,
  useQuery,
} from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import { type KbScope, kbKeys } from './keys';

export { type KbScope, kbKeys };

/** Execute a KB search query from feature queries or command palette. */
export function searchKbRecords(
  body: KbSearchPayload,
  signal?: AbortSignal
): Promise<KbSearchResult> {
  return throwOnErr(() => storageServiceClient.kb.search(body, signal));
}

export function invalidateKbAll() {
  return queryClient.invalidateQueries({ queryKey: kbKeys._def });
}

function kbBootstrapQueryOptions(
  accountId: string | undefined,
  enabled: boolean
) {
  return queryOptions<KbBootstrapResponse>({
    queryKey: kbKeys.bootstrap(accountId).queryKey,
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

function buildSmartGroupSearchPayload(params: {
  pred: KbSmartGroupPredicate | null | undefined;
  query: string;
  sort: KbSortField;
  sortDirection: KbSortDirection;
  pageCursor: string | null;
}): KbSearchPayload {
  const { pred, query, sort, sortDirection, pageCursor } = params;
  const combinedQuery = [pred?.query?.trim(), query].filter(Boolean).join(' ');
  return {
    query: combinedQuery || null,
    databaseId: pred?.databaseId ?? null,
    groupId: pred?.groupId ?? null,
    inboxState: pred?.inboxState ?? null,
    fileTypes: pred?.fileTypes,
    tagNames: pred?.tagNames,
    tagOptionIds: pred?.tagOptionIds,
    sort,
    sortDirection,
    limit: 50,
    cursor: pageCursor,
  };
}

async function fetchKbRecordsPage(params: {
  scope: KbScope;
  query: string;
  sort: KbSortField;
  sortDirection: KbSortDirection;
  smartGroupPredicate: KbSmartGroupPredicate | null | undefined;
  pageCursor: string | null;
  signal: AbortSignal;
}): Promise<KbSearchResult> {
  const { scope, query, sort, sortDirection, smartGroupPredicate, pageCursor } =
    params;
  if (scope.kind === 'smartGroup' && query.length === 0) {
    const result = await throwOnErr(() =>
      storageServiceClient.kb.runSmartGroup(
        scope.smartGroupId,
        { cursor: pageCursor },
        params.signal
      )
    );
    return {
      items: result.items,
      totalCount: result.totalCount,
      nextCursor: result.nextCursor ?? null,
    };
  }

  if (scope.kind === 'smartGroup') {
    let pred = smartGroupPredicate;
    if (pred === undefined) {
      const fresh = await throwOnErr(() =>
        storageServiceClient.kb.runSmartGroup(
          scope.smartGroupId,
          { limit: 1, cursor: null },
          params.signal
        )
      );
      pred = fresh.smartGroup.config.predicate;
    }
    return await searchKbRecords(
      buildSmartGroupSearchPayload({
        pred,
        query,
        sort,
        sortDirection,
        pageCursor,
      }),
      params.signal
    );
  }

  const resolvedDatabaseId =
    scope.kind === 'database' || scope.kind === 'group'
      ? scope.databaseId || null
      : null;

  return await searchKbRecords(
    {
      query: query || null,
      sort,
      sortDirection,
      limit: 50,
      cursor: pageCursor,
      inboxState: scope.kind === 'inbox' ? 'inbox' : null,
      databaseId: resolvedDatabaseId,
      groupId: scope.kind === 'group' ? scope.groupId : null,
      tagNames: scope.kind === 'tag' ? [scope.tagName] : undefined,
    },
    params.signal
  );
}

function kbRecordsQueryOptions(
  accountId: string | undefined,
  scope: KbScope,
  query: string,
  sort: KbSortField,
  sortDirection: KbSortDirection,
  smartGroupPredicate: KbSmartGroupPredicate | null | undefined,
  bootstrapPending: boolean,
  enabled: boolean
) {
  const isUnfilteredSmartGroup =
    scope.kind === 'smartGroup' && query.length === 0;
  const waitingForSmartGroupPredicate =
    scope.kind === 'smartGroup' &&
    query.length > 0 &&
    smartGroupPredicate === undefined &&
    bootstrapPending;

  return infiniteQueryOptions<
    KbSearchResult,
    Error,
    { pages: KbSearchResult[]; pageParams: (string | null)[] },
    readonly unknown[],
    string | null
  >({
    queryKey: kbKeys.records(accountId, {
      scope,
      query,
      sort: isUnfilteredSmartGroup ? undefined : sort,
      sortDirection: isUnfilteredSmartGroup ? undefined : sortDirection,
      smartGroupPredicate,
    }).queryKey,
    enabled: enabled && Boolean(accountId) && !waitingForSmartGroupPredicate,
    initialPageParam: null,
    getNextPageParam: (lastPage) => lastPage.nextCursor ?? undefined,
    queryFn: ({ pageParam, signal }) =>
      fetchKbRecordsPage({
        scope,
        query,
        sort,
        sortDirection,
        smartGroupPredicate,
        pageCursor: pageParam ?? null,
        signal,
      }),
    staleTime: 5_000,
  });
}

export function useKbRecordsQuery(params: {
  scope: Accessor<KbScope>;
  query: Accessor<string>;
  sort: Accessor<KbSortField>;
  sortDirection: Accessor<KbSortDirection>;
  smartGroupPredicate?: Accessor<KbSmartGroupPredicate | null | undefined>;
  bootstrapPending?: Accessor<boolean>;
  enabled?: Accessor<boolean>;
}) {
  const account = useQueryAccount();
  return useInfiniteQuery(() =>
    kbRecordsQueryOptions(
      account()?.userId,
      params.scope(),
      params.query().trim(),
      params.sort(),
      params.sortDirection(),
      params.smartGroupPredicate?.(),
      params.bootstrapPending?.() ?? false,
      params.enabled?.() ?? true
    )
  );
}

function kbRecordDetailQueryOptions(
  accountId: string | undefined,
  id: string | undefined
) {
  return queryOptions<KbRecordDetail>({
    queryKey: kbKeys.detail(accountId, id).queryKey,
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

export function useCaptureKbSourceMutation() {
  return useMutation(() => ({
    mutationFn: (body: CaptureKbSourceCommand) =>
      throwOnErr(() => storageServiceClient.kb.captureSource(body)),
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
