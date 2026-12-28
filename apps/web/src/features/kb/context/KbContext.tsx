import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { debouncedDependent } from '@core/util/debounce';
import { fireAndForget } from '@core/util/fireAndForget';
import type { KbRecordSummary } from '@service-storage/generated/schemas/kbRecordSummary';
import type { KbSmartGroup } from '@service-storage/generated/schemas/kbSmartGroup';
import type { KbSortField } from '@service-storage/generated/schemas/kbSortField';
import type { KbSortDirection } from '@service-storage/kb';
import {
  type Accessor,
  createContext,
  createEffect,
  createMemo,
  createSignal,
  type ParentProps,
  useContext,
} from 'solid-js';
import { fileToCreateKbRecordCommand } from '../core/file-capture';
import { buildKbUri, parseKbUri } from '../core/kb-uri';
import type { KbRecordType } from '../core/record-type';
import {
  createKbRecord,
  invalidateKbAll,
  type KbScope,
  useKbBootstrapQuery,
  useKbRecordDetailQuery,
  useKbRecordsQuery,
  useKbTagsQuery,
} from '../queries/use-kb';

export type KbInspectorTab = 'info' | 'preview' | 'links' | 'seeAlso' | 'tags';

export type KbDialogState =
  | { kind: 'closed' }
  | { kind: 'new-database' }
  | {
      kind: 'new-group';
      databaseId: string;
      parentGroupId?: string;
      parentGroupName?: string;
    }
  | { kind: 'quick-capture' }
  | { kind: 'new-smart-group' }
  | { kind: 'edit-smart-group'; smartGroup: KbSmartGroup }
  | { kind: 'smart-rules'; databaseId: string };

export interface KbInitialParams {
  recordId?: string;
  databaseId?: string;
  groupId?: string;
  smartGroupId?: string;
}

function scopeFromInitial(initial: KbInitialParams): KbScope {
  if (initial.smartGroupId) {
    return { kind: 'smartGroup', smartGroupId: initial.smartGroupId };
  }
  if (initial.groupId) {
    return {
      kind: 'group',
      groupId: initial.groupId,
      databaseId: initial.databaseId ?? '',
    };
  }
  if (initial.databaseId) {
    return { kind: 'database', databaseId: initial.databaseId };
  }
  return { kind: 'inbox' };
}

function scopeEquals(a: KbScope, b: KbScope): boolean {
  if (a.kind !== b.kind) return false;
  switch (a.kind) {
    case 'inbox':
      return true;
    case 'database':
      return b.kind === 'database' && a.databaseId === b.databaseId;
    case 'group':
      return (
        b.kind === 'group' &&
        a.groupId === b.groupId &&
        a.databaseId === b.databaseId
      );
    case 'smartGroup':
      return b.kind === 'smartGroup' && a.smartGroupId === b.smartGroupId;
    case 'tag':
      return b.kind === 'tag' && a.tagName === b.tagName;
  }
}

function serializeInitial(initial: KbInitialParams): string {
  return `${initial.recordId ?? ''}|${initial.databaseId ?? ''}|${initial.groupId ?? ''}|${initial.smartGroupId ?? ''}`;
}

/** A record's document, when it opens like any other document in the app. */
export interface KbDocument {
  id: string;
  name: string;
  fileType: string;
}

/** What the app around the library does with a record's document. */
export interface KbDocumentActions {
  open: (document: KbDocument) => void;
  addToBoard: (document: KbDocument) => void;
}

export function createKbContextValue(
  initial: KbInitialParams = {},
  documentActions?: KbDocumentActions
) {
  let lastInitialKey = serializeInitial(initial);
  const [scope, setScope] = createSignal<KbScope>(scopeFromInitial(initial));
  const [selectedRecordId, setSelectedRecordId] = createSignal<
    string | undefined
  >(initial.recordId);
  const [searchText, setSearchText] = createSignal('');
  const debouncedSearch = debouncedDependent(() => searchText().trim(), 150);
  const [recordType, setRecordType] = createSignal<KbRecordType | undefined>();
  const [sortField, setSortField] = createSignal<KbSortField>('updated_at');
  const [sortDirection, setSortDirection] =
    createSignal<KbSortDirection>('desc');
  const [isCapturingFiles, setIsCapturingFiles] = createSignal(false);
  const pendingCaptureBatches: Array<{
    files: File[];
    source: 'upload' | 'drag_drop';
    databaseId: string | undefined;
    groupId: string | undefined;
  }> = [];
  const [inspectorTab, setInspectorTab] = createSignal<KbInspectorTab>('info');
  const [mobileNavOpen, setMobileNavOpen] = createSignal(false);
  const [dialog, setDialogSignal] = createSignal<KbDialogState>({
    kind: 'closed',
  });

  const setDialog = (next: KbDialogState) => {
    if (next.kind !== 'closed') {
      setMobileNavOpen(false);
    }
    setDialogSignal(next);
  };

  const bootstrapQuery = useKbBootstrapQuery();
  const activeSmartGroup = createMemo(() => {
    const current = scope();
    if (current.kind !== 'smartGroup') return undefined;
    return bootstrapQuery.data?.smartGroups.find(
      (sg) => sg.id === current.smartGroupId
    );
  });
  const recordsQuery = useKbRecordsQuery({
    scope,
    query: debouncedSearch,
    type: recordType,
    sort: sortField,
    sortDirection,
    smartGroupPredicate: () => activeSmartGroup()?.config.predicate,
    bootstrapPending: () => bootstrapQuery.isPending && !bootstrapQuery.data,
  });
  const detailQuery = useKbRecordDetailQuery(selectedRecordId);

  const tagsDatabaseFilter = createMemo(() => {
    const current = scope();
    if (current.kind === 'database' || current.kind === 'group') {
      return current.databaseId || undefined;
    }
    return undefined;
  });
  const tagsQuery = useKbTagsQuery(tagsDatabaseFilter);

  const applyInitialParams = (next: KbInitialParams) => {
    const key = serializeInitial(next);
    if (key === lastInitialKey) return;
    lastInitialKey = key;
    const nextScope = scopeFromInitial(next);
    if (!scopeEquals(scope(), nextScope)) {
      setScope(nextScope);
    }
    setSelectedRecordId(next.recordId);
  };

  // Resolve initial group's databaseId once bootstrap arrives if URL omitted `?database=`.
  createEffect(() => {
    const boot = bootstrapQuery.data;
    const current = scope();
    if (!boot || current.kind !== 'group' || current.databaseId) return;
    const matchGroup = boot.groups.find((g) => g.projectId === current.groupId);
    if (matchGroup) {
      setScope({
        kind: 'group',
        groupId: current.groupId,
        databaseId: matchGroup.kbDatabaseId,
      });
    }
  });

  const visibleRecords = createMemo<KbRecordSummary[]>(() => {
    const pages = recordsQuery.data?.pages ?? [];
    if (pages.length === 0) return [];
    const seen = new Set<string>();
    const combined: KbRecordSummary[] = [];
    for (const page of pages) {
      for (const item of page.items) {
        if (!seen.has(item.id)) {
          seen.add(item.id);
          combined.push(item);
        }
      }
    }
    return combined;
  });

  const hasMoreRecords = () => Boolean(recordsQuery.hasNextPage);

  const loadMoreRecords = () => {
    if (!recordsQuery.hasNextPage || recordsQuery.isFetchingNextPage) return;
    fireAndForget(recordsQuery.fetchNextPage(), 'kb');
  };

  // Prefer database-wide server tag counts so the sidebar displays all tags across the database,
  // falling back to tags on loaded records while the tag list query is resolving.
  const visibleTags = createMemo(() => {
    const serverTags = tagsQuery.data;
    if (serverTags !== undefined) {
      return serverTags.map((tag) => ({
        name: tag.name,
        count: tag.recordCount,
      }));
    }
    const map = new Map<string, number>();
    for (const item of visibleRecords()) {
      for (const tag of item.tags) {
        map.set(tag.name, (map.get(tag.name) ?? 0) + 1);
      }
    }
    return [...map.entries()]
      .map(([name, count]) => ({ name, count }))
      .sort((a, b) => a.name.localeCompare(b.name));
  });

  const activeDatabaseId = createMemo(() => {
    const current = scope();
    if (current.kind === 'database' || current.kind === 'group') {
      return current.databaseId || bootstrapQuery.data?.defaultDatabaseId;
    }
    return bootstrapQuery.data?.defaultDatabaseId;
  });

  const activeGroupId = createMemo(() => {
    const current = scope();
    return current.kind === 'group' ? current.groupId : undefined;
  });

  const selectScope = (next: KbScope) => {
    setScope(next);
    setMobileNavOpen(false);
    setSelectedRecordId(undefined);
  };

  const selectRecord = (recordId: string | undefined) => {
    setSelectedRecordId(recordId);
  };

  const revealInGroup = (
    groupId: string | null | undefined,
    recordId: string
  ) => {
    const boot = bootstrapQuery.data;
    if (groupId && boot) {
      const grp = boot.groups.find((g) => g.projectId === groupId);
      if (grp) {
        setScope({
          kind: 'group',
          groupId: grp.projectId,
          databaseId: grp.kbDatabaseId,
        });
      }
    }
    setSelectedRecordId(recordId);
  };

  const handleSearchInput = (value: string) => {
    const parsed = parseKbUri(value);
    if (parsed.kind === 'id') {
      setSelectedRecordId(parsed.id);
      setSearchText('');
      return;
    }
    if (parsed.kind === 'invalid') {
      toast.failure(t('kb.uriInvalidScheme'));
      return;
    }
    setSearchText(value);
  };

  const copyItemLink = async (recordId: string) => {
    const uri = buildKbUri(recordId);
    if (parseKbUri(uri).kind !== 'id') {
      toast.failure(t('kb.uriInvalidScheme'));
      return;
    }
    try {
      await navigator.clipboard.writeText(uri);
      toast.success(t('kb.actionItemLinkCopied'));
    } catch {
      toast.failure(t('entityActions.toastCopyFailed', { count: 1 }));
    }
  };

  const captureFiles = async (
    files: File[],
    source: 'upload' | 'drag_drop' = 'upload'
  ) => {
    if (files.length === 0) return;
    pendingCaptureBatches.push({
      files: [...files],
      source,
      databaseId: activeDatabaseId(),
      groupId: activeGroupId(),
    });
    if (isCapturingFiles()) return;
    setIsCapturingFiles(true);
    try {
      while (pendingCaptureBatches.length > 0) {
        const batch = pendingCaptureBatches.shift();
        if (!batch) break;
        const capturedIds: string[] = [];
        let failedCount = 0;
        for (const file of batch.files) {
          try {
            const cmd = await fileToCreateKbRecordCommand(file, {
              databaseId: batch.databaseId,
              groupId: batch.groupId,
              captureSource: file.name.toLowerCase().endsWith('.eml')
                ? 'mail_forward'
                : batch.source,
            });
            const created = await createKbRecord(cmd);
            capturedIds.push(created.id);
          } catch {
            failedCount += 1;
          }
        }
        if (capturedIds.length > 0) {
          await invalidateKbAll();
          setSelectedRecordId(capturedIds[capturedIds.length - 1]);
          toast.success(
            t('kb.listCaptureToast', { count: capturedIds.length })
          );
        }
        if (failedCount > 0) {
          toast.failure(t('kb.listCaptureError'));
        }
      }
    } finally {
      setIsCapturingFiles(false);
    }
  };

  const copyRecordUri = (recordId: string) => {
    fireAndForget(copyItemLink(recordId), 'kb');
  };

  return {
    scope,
    selectScope,
    selectedRecordId,
    selectRecord,
    searchText,
    debouncedSearch,
    handleSearchInput,
    recordType,
    setRecordType,
    sortField,
    setSortField,
    sortDirection,
    setSortDirection,
    inspectorTab,
    setInspectorTab,
    mobileNavOpen,
    setMobileNavOpen,
    dialog,
    setDialog,
    bootstrapQuery,
    recordsQuery,
    tagsQuery,
    visibleRecords,
    hasMoreRecords,
    loadMoreRecords,
    detailQuery,
    visibleTags,
    activeDatabaseId,
    activeGroupId,
    revealInGroup,
    captureFiles,
    isCapturingFiles,
    copyRecordUri,
    documentActions,
    applyInitialParams,
  };
}

export type KbContextValue = ReturnType<typeof createKbContextValue>;

const KbContext = createContext<KbContextValue>();

export function KbProvider(
  props: ParentProps<{
    initial?: Accessor<KbInitialParams>;
    documentActions?: KbDocumentActions;
    value?: KbContextValue;
  }>
) {
  const value =
    props.value ??
    createKbContextValue(props.initial?.() ?? {}, props.documentActions);
  createEffect(() => {
    if (props.value) return;
    const next = props.initial?.();
    if (next) value.applyInitialParams(next);
  });
  return (
    <KbContext.Provider value={value}>{props.children}</KbContext.Provider>
  );
}

export function useKb(): KbContextValue {
  const ctx = useContext(KbContext);
  if (!ctx) throw new Error('useKb must be used inside KbProvider');
  return ctx;
}
