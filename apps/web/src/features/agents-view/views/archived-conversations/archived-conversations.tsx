import { createListController } from '@app/components/list';
import { SearchBar } from '@app/components/view-shell';
import { toEntityActionListState } from '@app/features/next-soup/actions';
import { MaybeSoupEntityActionDrawerManager } from '@app/features/soup';
import { t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { Key } from '@solid-primitives/keyed';
import { Button } from '@ui';
import { createMemo, type JSX, Show } from 'solid-js';
import { ConversationSkeleton } from '../../components/conversation-skeleton/conversation-skeleton';
import type { ConversationActions } from '../../context/conversation-actions';
import {
  conversationFacts,
  EMPTY_CONVERSATION_FILTERS,
} from '../../core/conversation-filters';
import type { ConversationSort } from '../../core/conversation-list';
import type { AgentsMode } from '../../core/mode';
import {
  type AgentConversationEntity,
  selectRecentAgentConversations,
} from '../../core/recent-conversations';
import { createConversationList } from '../../primitives/conversation-list';
import { focusConversationRow } from '../shared/conversation-row/focus-conversation-row';
import { ArchivedConversationRow } from './archived-conversation-row';

export function ArchivedConversations(props: {
  search: string;
  onSearchChange: (value: string) => void;
  importedArchives?: JSX.Element;
  conversations: AgentConversationEntity[];
  ownerId?: string;
  sort: ConversationSort;
  loading: boolean;
  error: boolean;
  loadingNextPage: boolean;
  hasNextPage: boolean;
  onLoadMore: () => void;
  onRetry: () => void;
  modeForConversation: (conversation: AgentConversationEntity) => AgentsMode;
  onOpenConversation: (
    conversation: AgentConversationEntity,
    event: MouseEvent
  ) => void;
  actions: ConversationActions;
}) {
  const rows = createMemo(() =>
    selectRecentAgentConversations(
      props.conversations,
      props.ownerId,
      props.search,
      props.sort
    )
  );
  const pending = () => {
    if (props.loading || props.loadingNextPage) return true;
    return props.hasNextPage && !props.error && rows().length === 0;
  };
  usePending('agents.archived.conversations', () => props.loading);
  const listState = createConversationList({
    conversations: () => [],
    archived: rows,
    filters: () => EMPTY_CONVERSATION_FILTERS,
    sort: () => props.sort,
    factsOf: (row) =>
      conversationFacts(row, props.modeForConversation(row), false),
    hasNextPage: () => props.hasNextPage,
    loading: () => props.loading,
    loadingNextPage: () => props.loadingNextPage,
    error: () => props.error,
    onLoadMore: props.onLoadMore,
    fill: () => 'archived',
  });
  const controller = createListController({
    items: rows,
    getKey: (row) => row.id,
    isSelectable: () => false,
  });
  let root: HTMLElement | undefined;
  const list = toEntityActionListState({
    controller,
    getEntity: (row) => row,
    restoreFocus: (id) => focusConversationRow(root, id),
  });
  const onScroll = (event: Event & { currentTarget: HTMLElement }) => {
    listState.loadMoreNearEnd(event.currentTarget);
  };

  return (
    <MaybeSoupEntityActionDrawerManager>
      <section
        ref={root}
        tabIndex={-1}
        class="flex min-h-0 flex-1 flex-col gap-4 overflow-auto px-6 py-4 outline-none"
        aria-label={t('viewMenus.archived')}
        onScroll={onScroll}
      >
        <header class="flex shrink-0 items-center justify-between gap-1.5">
          <div class="flex items-center gap-1.5">
            <h1 class="text-sm font-semibold text-ink">
              {t('viewMenus.archived')}
            </h1>
          </div>
          <SearchBar
            class="w-[200px]"
            label={t('agentWork.searchArchived')}
            placeholder={t('agentWork.searchArchived')}
            value={props.search}
            onValueChange={props.onSearchChange}
          />
        </header>
        {props.importedArchives}
        <div class="flex flex-col gap-1">
          <h2 class="flex items-center gap-1.5 px-2 py-1 text-xs font-medium text-ink-muted">
            {t('agentWork.archiveRox')}
            {/* Unknown until it loads; more than shown while pages remain. */}
            <Show when={!pending() && !props.error}>
              <span class="text-ink-extra-muted tabular-nums">
                {rows().length}
                {props.hasNextPage ? '+' : ''}
              </span>
            </Show>
          </h2>
          <Show when={rows().length > 0}>
            <div
              class="flex shrink-0 items-center gap-4 px-3 text-xs font-medium text-ink-extra-muted"
              aria-hidden="true"
            >
              <span class="min-w-0 flex-1">{t('agentWork.nameColumn')}</span>
              <span class="w-[220px] shrink-0">
                {t('agentWork.codeColumn')}
              </span>
              <span class="w-40 shrink-0 text-right">
                {t('agentWork.archivedColumn')}
              </span>
            </div>
          </Show>
          <div class="flex flex-col gap-1">
            <Key each={rows()} by="id">
              {(row) => (
                <ArchivedConversationRow
                  conversation={row()}
                  mode={props.modeForConversation(row())}
                  list={list}
                  actions={props.actions}
                  onOpen={(event) => props.onOpenConversation(row(), event)}
                />
              )}
            </Key>
            <Show when={!pending() && !props.error && rows().length === 0}>
              <Show
                when={props.search.trim()}
                fallback={
                  <div class="grid justify-items-center gap-1 py-8 text-center text-sm">
                    <p class="font-medium text-ink">
                      {t('agentWork.archiveRoxEmpty')}
                    </p>
                    <p class="text-ink-muted">
                      {t('agentWork.archiveRoxEmptyHint')}
                    </p>
                  </div>
                }
              >
                {(search) => (
                  <div class="grid justify-items-center gap-2 py-8 text-center text-sm">
                    <p class="text-ink-muted wrap-anywhere">
                      {t('agentWork.archiveRoxNoMatches', { search: search() })}
                    </p>
                    <Button
                      variant="secondary"
                      size="sm"
                      onClick={() => props.onSearchChange('')}
                    >
                      {t('agentWork.clearArchiveSearch')}
                    </Button>
                  </div>
                )}
              </Show>
            </Show>
            <Show when={pending()}>
              <ConversationSkeleton rows={3} />
            </Show>
            <Show when={props.error}>
              <Button variant="ghost" size="sm" onClick={props.onRetry}>
                {t('agentWork.retryLoading')}
              </Button>
            </Show>
            <Show
              when={props.hasNextPage && !props.loadingNextPage && !props.error}
            >
              <Button variant="ghost" size="sm" onClick={props.onLoadMore}>
                {t('agentWork.loadMoreActivity')}
              </Button>
            </Show>
          </div>
        </div>
      </section>
    </MaybeSoupEntityActionDrawerManager>
  );
}
