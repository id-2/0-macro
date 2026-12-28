import { formatLocale, t } from '@app/lib/i18n';
import { HeaderActionGroup } from '@components/app/HeaderActionGroup';
import { fireAndForget } from '@core/util/fireAndForget';
import ArrowDownIcon from '@icon/system/regular/arrow-down.svg';
import FileTextIcon from '@icon/system/regular/file-text.svg';
import ListIcon from '@icon/system/regular/list.svg';
import MagnifyingGlassIcon from '@icon/system/regular/magnifying-glass.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import UploadSimpleIcon from '@icon/system/regular/upload-simple.svg';
import type { KbRecordSummary } from '@service-storage/generated/schemas/kbRecordSummary';
import type { KbSortField } from '@service-storage/generated/schemas/kbSortField';
import { Badge, Button, cn, EmptyStatePanel, InputGroup } from '@ui';
import { Skeleton } from '@ui/components/Skeleton';
import { createSignal, For, Match, Show, Switch } from 'solid-js';
import { match } from 'ts-pattern';
import { useKb } from '../context/KbContext';
import { kbDatabaseLabel } from '../core/database-label';
import { MAX_KB_FILE_CAPTURE_BYTES } from '../core/file-capture';
import type { KbScope } from '../queries/use-kb';
import { KbTypeFilter } from './KbTypeFilter';

const SORT_FIELDS: readonly KbSortField[] = [
  'updated_at',
  'created_at',
  'name',
  'rank',
];

function sortFieldLabel(field: KbSortField): string {
  return match(field)
    .with('rank', () => t('kb.listSortRank'))
    .with('created_at', () => t('kb.listSortCreatedAt'))
    .with('name', () => t('kb.listSortName'))
    .with('updated_at', () => t('kb.listSortUpdatedAt'))
    .exhaustive();
}

function emptyCollectionCopy(kind: KbScope['kind']): {
  title: string;
  description: string;
} {
  return match(kind)
    .with('inbox', () => ({
      title: t('kb.listEmptyInboxTitle'),
      description: t('kb.listEmptyInboxDescription'),
    }))
    .with('smartGroup', () => ({
      title: t('kb.listEmptySmartGroupTitle'),
      description: t('kb.listEmptySmartGroupDescription'),
    }))
    .with('tag', () => ({
      title: t('kb.listEmptyTagTitle'),
      description: t('kb.listEmptyTagDescription'),
    }))
    .with('database', 'group', () => ({
      title: t('kb.listEmptyTitle'),
      description: t('kb.listEmptyDescription'),
    }))
    .exhaustive();
}

/** The files a drop or an upload takes, and how large they may be. */
function dropzoneHint(): string {
  return t('kb.listDropzoneHint', {
    limit: MAX_KB_FILE_CAPTURE_BYTES / (1024 * 1024),
  });
}

/** A place with no records yet, and what puts one there. */
function KbEmptyCollection(props: { scope: KbScope; onUpload: () => void }) {
  const kb = useKb();
  const copy = () => emptyCollectionCopy(props.scope.kind);
  // A new record lands in the Inbox or a group; it would not show up here.
  const takesRecords = () =>
    props.scope.kind !== 'smartGroup' && props.scope.kind !== 'tag';
  return (
    <EmptyStatePanel
      title={copy().title}
      description={copy().description}
      primaryAction={
        takesRecords()
          ? {
              label: t('kb.actionUploadFiles'),
              icon: UploadSimpleIcon,
              onClick: () => props.onUpload(),
            }
          : undefined
      }
      secondaryAction={
        takesRecords()
          ? {
              label: t('kb.actionQuickNote'),
              icon: PlusIcon,
              onClick: () => kb.setDialog({ kind: 'quick-capture' }),
            }
          : undefined
      }
    >
      <Show when={takesRecords()}>
        <div
          class="flex flex-col gap-1 text-xs/5 text-ink-muted"
          data-testid="kb-empty-formats"
        >
          <p>{dropzoneHint()}</p>
          <p>{t('kb.listProcessingHint')}</p>
        </div>
      </Show>
    </EmptyStatePanel>
  );
}

export function KbRecordList() {
  const kb = useKb();
  const [dragOver, setDragOver] = createSignal(false);
  let fileInputRef: HTMLInputElement | undefined;

  const dateFormatter = () =>
    new Intl.DateTimeFormat(formatLocale(), {
      month: 'short',
      day: 'numeric',
    });

  const scopeTitle = (): string => {
    const current = kb.scope();
    const boot = kb.bootstrapQuery.data;
    return match(current)
      .with({ kind: 'inbox' }, () => t('kb.navInbox'))
      .with({ kind: 'database' }, (s) => {
        const database = boot?.databases.find((db) => db.id === s.databaseId);
        return database ? kbDatabaseLabel(database) : t('kb.navDatabases');
      })
      .with(
        { kind: 'group' },
        (s) =>
          boot?.groups.find((g) => g.projectId === s.groupId)?.name ??
          t('kb.navGroups')
      )
      .with(
        { kind: 'smartGroup' },
        (s) =>
          boot?.smartGroups.find((sg) => sg.id === s.smartGroupId)?.name ??
          t('kb.navSmartGroups')
      )
      .with({ kind: 'tag' }, (s) => s.tagName)
      .exhaustive();
  };

  const isSortDisabled = () =>
    kb.scope().kind === 'smartGroup' &&
    kb.searchText().trim().length === 0 &&
    !kb.recordType();

  const handleFileInput = (files: FileList | null) => {
    if (!files || files.length === 0) return;
    fireAndForget(kb.captureFiles(Array.from(files), 'upload'), 'kb');
  };

  const handleDrop = (event: DragEvent) => {
    event.preventDefault();
    setDragOver(false);
    const files = event.dataTransfer?.files;
    if (files && files.length > 0) {
      fireAndForget(kb.captureFiles(Array.from(files), 'drag_drop'), 'kb');
    }
  };

  const toggleSort = (field: KbSortField) => {
    if (kb.sortField() === field) {
      kb.setSortDirection(kb.sortDirection() === 'desc' ? 'asc' : 'desc');
    } else {
      kb.setSortField(field);
      kb.setSortDirection(field === 'name' ? 'asc' : 'desc');
    }
  };

  const records = (): KbRecordSummary[] => kb.visibleRecords();

  return (
    <div
      class={cn(
        'flex h-full min-h-0 flex-col bg-surface',
        dragOver() && 'ring-2 ring-inset ring-accent'
      )}
      onDragOver={(e) => {
        e.preventDefault();
        setDragOver(true);
      }}
      onDragLeave={() => setDragOver(false)}
      onDrop={handleDrop}
      data-testid="kb-record-list-pane"
    >
      {/* Header */}
      <div class="flex flex-wrap items-center justify-between gap-2 border-b border-edge-muted px-3 py-2">
        <div class="flex min-w-0 items-center gap-2">
          <Button
            size="icon-sm"
            variant="ghost"
            class="@min-[62rem]/kb:hidden"
            aria-label={t('kb.openNavigation')}
            data-testid="kb-mobile-nav-trigger"
            onClick={() => kb.setMobileNavOpen(true)}
          >
            <ListIcon class="size-4" />
          </Button>
          <div class="flex min-w-0 items-baseline gap-2">
            <h1 class="truncate text-sm font-semibold text-ink">
              {scopeTitle()}
            </h1>
            <Show when={kb.recordsQuery.data?.pages[0]}>
              {(firstPage) => (
                <span class="shrink-0 text-xs text-ink-muted">
                  {t('kb.countRecords', { count: firstPage().totalCount })}
                </span>
              )}
            </Show>
          </div>
        </div>

        <HeaderActionGroup label={t('kb.title')}>
          <Button
            size="sm"
            variant="ghost"
            data-testid="kb-upload-files-btn"
            onClick={() => fileInputRef?.click()}
          >
            <UploadSimpleIcon class="size-3.5" />
            <span>{t('kb.actionUploadFiles')}</span>
          </Button>
          <Button
            size="sm"
            variant="ghost"
            data-testid="kb-quick-note-btn"
            onClick={() => kb.setDialog({ kind: 'quick-capture' })}
          >
            <PlusIcon class="size-3.5" />
            <span>{t('kb.actionQuickNote')}</span>
          </Button>
        </HeaderActionGroup>
      </div>

      {/* Search + Sort Bar + Hidden multi-file input */}
      <div class="flex flex-wrap items-center gap-2 border-b border-edge-muted px-3 py-2">
        <InputGroup class="min-w-48 flex-1">
          <InputGroup.Addon align="inline-start">
            <MagnifyingGlassIcon class="size-3.5 text-ink-muted" />
          </InputGroup.Addon>
          <InputGroup.Input
            value={kb.searchText()}
            placeholder={t('kb.listSearchPlaceholder')}
            aria-label={t('kb.listSearchLabel')}
            data-testid="kb-search-input"
            onInput={(e) => kb.handleSearchInput(e.currentTarget.value)}
          />
          <Show when={kb.searchText().length > 0}>
            <InputGroup.ClearButton />
          </Show>
        </InputGroup>

        <KbTypeFilter />

        <div
          role="group"
          aria-label={t('kb.listSortBy')}
          class="flex flex-wrap items-center gap-1"
        >
          <For each={SORT_FIELDS}>
            {(field) => (
              <Button
                size="xs"
                variant={kb.sortField() === field ? 'secondary' : 'ghost'}
                disabled={isSortDisabled()}
                aria-pressed={kb.sortField() === field}
                data-testid={`kb-sort-${field}`}
                onClick={() => toggleSort(field)}
              >
                {sortFieldLabel(field)}
                <Show when={kb.sortField() === field}>
                  <ArrowDownIcon
                    class={cn(
                      'size-3',
                      kb.sortDirection() === 'asc' && 'rotate-180'
                    )}
                    aria-hidden="true"
                  />
                  <span class="sr-only">
                    {kb.sortDirection() === 'asc'
                      ? t('kb.listSortAsc')
                      : t('kb.listSortDesc')}
                  </span>
                </Show>
              </Button>
            )}
          </For>
        </div>

        <input
          ref={fileInputRef}
          type="file"
          multiple
          accept=".pdf,.md,.markdown,.html,.htm,.eml,.txt,.png,.jpg,.jpeg,.webp"
          class="hidden"
          data-testid="kb-file-input"
          onChange={(e) => {
            handleFileInput(e.currentTarget.files);
            e.currentTarget.value = '';
          }}
        />
      </div>

      {/* What can be dropped here; an empty collection says it itself */}
      <Show when={records().length > 0}>
        <div class="border-b border-edge-muted px-3 py-1.5 text-xs text-ink-muted">
          {dropzoneHint()}
        </div>
      </Show>

      <div class="min-h-0 flex-1 overflow-y-auto touch:pb-[calc(var(--mobile-content-inset-bottom,0px)+1rem)]">
        <Switch>
          <Match when={kb.recordsQuery.isPending && !kb.recordsQuery.data}>
            <Skeleton.List
              label={t('kb.loading')}
              count={5}
              variant="entity"
              class="p-2"
            />
          </Match>

          <Match when={kb.recordsQuery.isError && records().length === 0}>
            <EmptyStatePanel
              title={t('kb.loadError')}
              primaryAction={{
                label: t('kb.retry'),
                onClick: () => fireAndForget(kb.recordsQuery.refetch(), 'kb'),
              }}
            />
          </Match>

          {/* Nothing of the chosen type: the filter is undone, not the
              collection filled. */}
          <Match when={records().length === 0 && kb.recordType()}>
            <EmptyStatePanel
              title={t('kb.listNoMatchesTitle')}
              description={t('kb.listNoTypeMatchesDescription')}
              primaryAction={{
                label: t('kb.listShowAllTypes'),
                onClick: () => kb.setRecordType(undefined),
              }}
            />
          </Match>

          <Match when={records().length === 0}>
            {/* A search that found nothing is not an empty collection: it is
                undone, not filled. */}
            <Show
              when={kb.debouncedSearch()}
              fallback={
                <KbEmptyCollection
                  scope={kb.scope()}
                  onUpload={() => fileInputRef?.click()}
                />
              }
            >
              {(query) => (
                <EmptyStatePanel
                  title={t('kb.listNoMatchesTitle')}
                  description={t('kb.listNoMatchesDescription', {
                    query: query(),
                    scope: scopeTitle(),
                  })}
                  primaryAction={{
                    label: t('kb.listClearSearch'),
                    onClick: () => kb.handleSearchInput(''),
                  }}
                />
              )}
            </Show>
          </Match>

          <Match when={records().length > 0}>
            <div class="divide-y divide-edge-muted">
              <For each={records()}>
                {(item) => {
                  const selected = () => kb.selectedRecordId() === item.id;
                  return (
                    <button
                      type="button"
                      data-testid={`kb-record-row-${item.id}`}
                      aria-current={selected() ? 'true' : undefined}
                      onClick={() => kb.selectRecord(item.id)}
                      class={cn(
                        'flex w-full items-center gap-2.5 px-3 py-2 text-left outline-none transition-colors focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent/70',
                        selected()
                          ? 'bg-accent/10 hover:bg-accent/14'
                          : 'hover:bg-hover'
                      )}
                    >
                      <FileTextIcon class="size-4 shrink-0 text-ink-muted" />
                      <div class="min-w-0 flex-1">
                        <div class="flex items-center gap-1.5">
                          <span class="truncate text-xs font-medium text-ink">
                            {item.name}
                          </span>
                          <Badge size="sm" variant="secondary">
                            {item.fileType.toUpperCase()}
                          </Badge>
                          <Show when={item.isReplicant}>
                            <Badge
                              size="sm"
                              variant="accent"
                              data-testid={`kb-row-replicant-${item.id}`}
                            >
                              {t('kb.badgeReplicant')}
                            </Badge>
                          </Show>
                          <Show when={kb.sortField() === 'rank'}>
                            <span class="text-[11px] tabular-nums text-ink-extra-muted">
                              {item.rank.toFixed(2)}
                            </span>
                          </Show>
                        </div>
                        <Show when={item.snippet}>
                          <p class="truncate text-[11px] text-ink-muted">
                            {item.snippet}
                          </p>
                        </Show>
                        <div class="mt-0.5 flex flex-wrap items-center gap-1">
                          <span class="text-[11px] text-ink-muted">
                            {item.groupName ?? t('kb.listUnfiled')}
                          </span>
                          <For each={item.tags.slice(0, 3)}>
                            {(tag) => (
                              <Badge size="sm" variant="accent">
                                {tag.name}
                              </Badge>
                            )}
                          </For>
                        </div>
                      </div>
                      <span class="shrink-0 text-[11px] tabular-nums text-ink-muted">
                        {dateFormatter().format(new Date(item.updatedAt))}
                      </span>
                    </button>
                  );
                }}
              </For>
              <Show
                when={
                  kb.recordsQuery.isFetchNextPageError ||
                  kb.recordsQuery.isError
                }
              >
                <div
                  class="flex items-center justify-between gap-2 border-t border-edge-muted bg-hover px-3 py-2 text-xs text-ink-muted"
                  data-testid="kb-load-more-error"
                >
                  <span>{t('kb.loadError')}</span>
                  <Button
                    size="xs"
                    variant="ghost"
                    onClick={() => {
                      if (kb.recordsQuery.isFetchNextPageError) {
                        kb.loadMoreRecords();
                      } else {
                        fireAndForget(kb.recordsQuery.refetch(), 'kb');
                      }
                    }}
                  >
                    {t('kb.retry')}
                  </Button>
                </div>
              </Show>
              <Show when={kb.hasMoreRecords()}>
                <div class="flex justify-center p-2">
                  <Button
                    size="xs"
                    variant="ghost"
                    disabled={kb.recordsQuery.isFetchingNextPage}
                    data-testid="kb-load-more-btn"
                    onClick={() => kb.loadMoreRecords()}
                  >
                    {t('common.showMore')}
                  </Button>
                </div>
              </Show>
            </div>
          </Match>
        </Switch>
      </div>
    </div>
  );
}
