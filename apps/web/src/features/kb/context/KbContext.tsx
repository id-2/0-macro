import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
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
import {
  type KbScope,
  useCreateKbRecordMutation,
  useKbBootstrapQuery,
  useKbRecordDetailQuery,
  useKbRecordsQuery,
} from '../queries/use-kb';

export type KbInspectorTab = 'info' | 'preview' | 'links' | 'seeAlso' | 'tags';

export type KbDialogState =
  | { kind: 'closed' }
  | { kind: 'new-database' }
  | { kind: 'new-group'; databaseId: string }
  | { kind: 'quick-capture' }
  | { kind: 'new-smart-group' }
  | { kind: 'edit-smart-group'; smartGroup: KbSmartGroup };

export interface KbInitialParams {
  recordId?: string;
  databaseId?: string;
  groupId?: string;
  smartGroupId?: string;
}

export function createKbContextValue(initial: KbInitialParams = {}) {
  const initialScope = (): KbScope => {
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
  };

  const [scope, setScope] = createSignal<KbScope>(initialScope());
  const [selectedRecordId, setSelectedRecordId] = createSignal<
    string | undefined
  >(initial.recordId);
  const [searchText, setSearchText] = createSignal('');
  const [sortField, setSortField] = createSignal<KbSortField>('updated_at');
  const [sortDirection, setSortDirection] =
    createSignal<KbSortDirection>('desc');
  const [inspectorTab, setInspectorTab] = createSignal<KbInspectorTab>('info');
  const [mobileNavOpen, setMobileNavOpen] = createSignal(false);
  const [dialog, setDialog] = createSignal<KbDialogState>({ kind: 'closed' });

  const bootstrapQuery = useKbBootstrapQuery();
  const recordsQuery = useKbRecordsQuery({
    scope,
    query: searchText,
    sort: sortField,
    sortDirection,
  });
  const detailQuery = useKbRecordDetailQuery(selectedRecordId);
  const createRecordMutation = useCreateKbRecordMutation();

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

  // Collect all known tags across visible records for sidebar filtering.
  const visibleTags = createMemo(() => {
    const map = new Map<string, number>();
    const items = recordsQuery.data?.items ?? [];
    for (const item of items) {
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
      return current.databaseId;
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
    try {
      await navigator.clipboard.writeText(uri);
      toast.success(t('kb.actionItemLinkCopied'));
    } catch {
      toast.failure(t('kb.uriInvalidScheme'));
    }
  };

  const captureFiles = async (
    files: File[],
    source: 'upload' | 'drag_drop' = 'upload'
  ) => {
    if (files.length === 0) return;
    try {
      const targetDb = activeDatabaseId();
      const targetGroup = activeGroupId();
      let lastId: string | undefined;
      for (const file of files) {
        const cmd = await fileToCreateKbRecordCommand(file, {
          databaseId: targetDb,
          groupId: targetGroup,
          captureSource: file.name.toLowerCase().endsWith('.eml')
            ? 'mail_forward'
            : source,
        });
        const created = await createRecordMutation.mutateAsync(cmd);
        lastId = created.id;
      }
      if (lastId) setSelectedRecordId(lastId);
      toast.success(t('kb.listCaptureToast', { count: files.length }));
    } catch {
      toast.failure(t('kb.listCaptureError'));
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
    handleSearchInput,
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
    detailQuery,
    visibleTags,
    activeDatabaseId,
    activeGroupId,
    revealInGroup,
    captureFiles,
    isCapturingFiles: () => createRecordMutation.isPending,
    copyRecordUri,
  };
}

export type KbContextValue = ReturnType<typeof createKbContextValue>;

const KbContext = createContext<KbContextValue>();

export function KbProvider(
  props: ParentProps<{ initial?: Accessor<KbInitialParams> }>
) {
  const value = createKbContextValue(props.initial?.() ?? {});
  return (
    <KbContext.Provider value={value}>{props.children}</KbContext.Provider>
  );
}

export function useKb(): KbContextValue {
  const ctx = useContext(KbContext);
  if (!ctx) throw new Error('useKb must be used inside KbProvider');
  return ctx;
}
