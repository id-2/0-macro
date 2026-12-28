import { throwOnErr } from '@core/util/result';
import { useQueryAccount } from '@queries/auth/use-query-account';
import { queryClient } from '@queries/client';
import { storageServiceClient } from '@service-storage/client';
import type { CaptureKbSourceCommand } from '@service-storage/generated/schemas/captureKbSourceCommand';
import type { CreateKbDatabaseCommand } from '@service-storage/generated/schemas/createKbDatabaseCommand';
import type { CreateKbGroupCommand } from '@service-storage/generated/schemas/createKbGroupCommand';
import type { CreateKbRecordCommand } from '@service-storage/generated/schemas/createKbRecordCommand';
import type { CreateKbReplicantCommand } from '@service-storage/generated/schemas/createKbReplicantCommand';
import type { CreateKbSmartRuleCommand } from '@service-storage/generated/schemas/createKbSmartRuleCommand';
import type { KbBootstrapResponse } from '@service-storage/generated/schemas/kbBootstrapResponse';
import type { KbClassifyResponse } from '@service-storage/generated/schemas/kbClassifyResponse';
import type { KbRecordDetail } from '@service-storage/generated/schemas/kbRecordDetail';
import type { KbRecordSummary } from '@service-storage/generated/schemas/kbRecordSummary';
import type { KbSearchResult } from '@service-storage/generated/schemas/kbSearchResult';
import type { KbSmartGroupPredicate } from '@service-storage/generated/schemas/kbSmartGroupPredicate';
import type { KbSmartRule } from '@service-storage/generated/schemas/kbSmartRule';
import type { KbSmartRuleRunResult } from '@service-storage/generated/schemas/kbSmartRuleRunResult';
import type { KbSortField } from '@service-storage/generated/schemas/kbSortField';
import type { KbTagCount } from '@service-storage/generated/schemas/kbTagCount';
import type { UpdateKbRecordCommand } from '@service-storage/generated/schemas/updateKbRecordCommand';
import type { UpdateKbRecordTagsCommand } from '@service-storage/generated/schemas/updateKbRecordTagsCommand';
import type { UpdateKbSmartRuleCommand } from '@service-storage/generated/schemas/updateKbSmartRuleCommand';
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
import { type KbRecordType, kbTypeFilter } from '../core/record-type';
import { type KbScope, kbKeys } from './keys';

export { type KbScope, kbKeys };

/** Execute a KB search query from feature queries or command palette. */
export function searchKbRecords(
  body: KbSearchPayload,
  signal?: AbortSignal
): Promise<KbSearchResult> {
  return throwOnErr(() => storageServiceClient.kb.search(body, signal));
}

/** Capture a KB record payload directly from multi-file upload or drag-drop batches. */
export function createKbRecord(
  body: CreateKbRecordCommand
): Promise<KbRecordSummary> {
  return throwOnErr(() => storageServiceClient.kb.createRecord(body));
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

const NO_RECORDS: KbSearchResult = {
  items: [],
  totalCount: 0,
  nextCursor: null,
};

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
  type: KbRecordType | undefined;
  sort: KbSortField;
  sortDirection: KbSortDirection;
  smartGroupPredicate: KbSmartGroupPredicate | null | undefined;
  pageCursor: string | null;
  signal: AbortSignal;
}): Promise<KbSearchResult> {
  const {
    scope,
    query,
    type,
    sort,
    sortDirection,
    smartGroupPredicate,
    pageCursor,
  } = params;
  if (scope.kind === 'smartGroup' && query.length === 0 && !type) {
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
    const filter = kbTypeFilter(type, pred?.fileTypes);
    if (!filter) return NO_RECORDS;
    return await searchKbRecords(
      {
        ...buildSmartGroupSearchPayload({
          pred,
          query,
          sort,
          sortDirection,
          pageCursor,
        }),
        ...filter,
      },
      params.signal
    );
  }

  const resolvedDatabaseId =
    scope.kind === 'database' || scope.kind === 'group'
      ? scope.databaseId || null
      : null;

  return await searchKbRecords(
    {
      ...kbTypeFilter(type),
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
  type: KbRecordType | undefined,
  sort: KbSortField,
  sortDirection: KbSortDirection,
  smartGroupPredicate: KbSmartGroupPredicate | null | undefined,
  bootstrapPending: boolean,
  enabled: boolean
) {
  const isUnfilteredSmartGroup =
    scope.kind === 'smartGroup' && query.length === 0 && !type;
  const waitingForSmartGroupPredicate =
    scope.kind === 'smartGroup' &&
    !isUnfilteredSmartGroup &&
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
      type,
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
        type,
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
  type: Accessor<KbRecordType | undefined>;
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
      params.type(),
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

function kbRecordBlobQueryOptions(
  accountId: string | undefined,
  id: string | undefined,
  enabled: boolean
) {
  return queryOptions<Uint8Array<ArrayBuffer>>({
    queryKey: kbKeys.blob(accountId, id).queryKey,
    enabled: enabled && Boolean(accountId) && Boolean(id),
    queryFn: ({ signal }) => {
      if (!id) throw new Error('Missing KB record id');
      return throwOnErr(() =>
        storageServiceClient.kb.getRecordBlob(id, signal)
      );
    },
    staleTime: 60_000,
  });
}

export function useKbRecordBlobQuery(
  recordId: Accessor<string | undefined>,
  enabled: Accessor<boolean> = () => true
) {
  const account = useQueryAccount();
  return useQuery<Uint8Array<ArrayBuffer>>(() =>
    kbRecordBlobQueryOptions(account()?.userId, recordId(), enabled())
  );
}

function kbTagsQueryOptions(
  accountId: string | undefined,
  databaseId: string | null | undefined,
  enabled: boolean
) {
  return queryOptions<KbTagCount[]>({
    queryKey: kbKeys.tags(accountId, databaseId).queryKey,
    enabled: enabled && Boolean(accountId),
    queryFn: async ({ signal }) => {
      const res = await throwOnErr(() =>
        storageServiceClient.kb.listTags(databaseId ?? undefined, signal)
      );
      return res.tags;
    },
    staleTime: 10_000,
  });
}

export function useKbTagsQuery(
  databaseId: Accessor<string | null | undefined>,
  enabled: Accessor<boolean> = () => true
) {
  const account = useQueryAccount();
  return useQuery<KbTagCount[]>(() =>
    kbTagsQueryOptions(account()?.userId, databaseId(), enabled())
  );
}

function kbSmartRulesQueryOptions(
  accountId: string | undefined,
  databaseId: string | undefined,
  enabled: boolean
) {
  return queryOptions<KbSmartRule[]>({
    queryKey: kbKeys.smartRules(accountId, databaseId).queryKey,
    enabled: enabled && Boolean(accountId) && Boolean(databaseId),
    queryFn: async ({ signal }) => {
      if (!databaseId) throw new Error('Missing KB database id');
      const res = await throwOnErr(() =>
        storageServiceClient.kb.listSmartRules(databaseId, signal)
      );
      return res.rules;
    },
    staleTime: 10_000,
  });
}

export function useKbSmartRulesQuery(
  databaseId: Accessor<string | undefined>,
  enabled: Accessor<boolean> = () => true
) {
  const account = useQueryAccount();
  return useQuery<KbSmartRule[]>(() =>
    kbSmartRulesQueryOptions(account()?.userId, databaseId(), enabled())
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
    mutationFn: (body: CreateKbRecordCommand) => createKbRecord(body),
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

export function useAddKbReplicantMutation() {
  return useMutation(() => ({
    mutationFn: (args: { id: string; body: CreateKbReplicantCommand }) =>
      throwOnErr(() =>
        storageServiceClient.kb.addReplicant(args.id, args.body)
      ),
    onSuccess: invalidateKbAll,
  }));
}

export function useRemoveKbReplicantMutation() {
  return useMutation(() => ({
    mutationFn: (args: { id: string; groupId: string }) =>
      throwOnErr(() =>
        storageServiceClient.kb.removeReplicant(args.id, args.groupId)
      ),
    onSuccess: invalidateKbAll,
  }));
}

export function useClassifyKbRecordMutation() {
  return useMutation(() => ({
    mutationFn: (id: string): Promise<KbClassifyResponse> =>
      throwOnErr(() => storageServiceClient.kb.classifyRecord(id)),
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

export function useCreateKbSmartRuleMutation() {
  return useMutation(() => ({
    mutationFn: (body: CreateKbSmartRuleCommand) =>
      throwOnErr(() => storageServiceClient.kb.createSmartRule(body)),
    onSuccess: invalidateKbAll,
  }));
}

export function useUpdateKbSmartRuleMutation() {
  return useMutation(() => ({
    mutationFn: (args: { id: string; body: UpdateKbSmartRuleCommand }) =>
      throwOnErr(() =>
        storageServiceClient.kb.updateSmartRule(args.id, args.body)
      ),
    onSuccess: invalidateKbAll,
  }));
}

export function useDeleteKbSmartRuleMutation() {
  return useMutation(() => ({
    mutationFn: (id: string) =>
      throwOnErr(() => storageServiceClient.kb.deleteSmartRule(id)),
    onSuccess: invalidateKbAll,
  }));
}

export function useRunKbSmartRuleMutation() {
  return useMutation(() => ({
    mutationFn: (id: string): Promise<KbSmartRuleRunResult> =>
      throwOnErr(() => storageServiceClient.kb.runSmartRule(id)),
    // A run that fails keeps the records it changed before.
    onSettled: invalidateKbAll,
  }));
}
