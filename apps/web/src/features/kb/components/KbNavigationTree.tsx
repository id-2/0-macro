import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { isDesktopPlatform } from '@core/util/platform';
import FolderSimpleIcon from '@icon/system/regular/folder-simple.svg';
import FunnelIcon from '@icon/system/regular/funnel.svg';
import PencilSimpleIcon from '@icon/system/regular/pencil-simple.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import SparkleIcon from '@icon/system/regular/sparkle.svg';
import TagIcon from '@icon/system/regular/tag.svg';
import TrashIcon from '@icon/system/regular/trash.svg';
import TrayIcon from '@icon/system/regular/tray.svg';
import BooksIcon from '@phosphor/books.svg';
import type { KbBootstrapResponse } from '@service-storage/generated/schemas/kbBootstrapResponse';
import type { KbGroup } from '@service-storage/generated/schemas/kbGroup';
import { Badge, Button, cn } from '@ui';
import { type Accessor, For, type JSX, Show } from 'solid-js';
import { type KbDialogState, useKb } from '../context/KbContext';
import { kbDatabaseLabel } from '../core/database-label';
import {
  invalidateKbAll,
  type KbScope,
  useDeleteKbSmartGroupMutation,
} from '../queries/use-kb';
import { KbLocalFolders } from './KbLocalFolders';

export interface KbNavigationTreeModel {
  scope: Accessor<KbScope>;
  selectScope: (next: KbScope) => void;
  setMobileNavOpen: (open: boolean) => void;
  setDialog: (next: KbDialogState) => void;
  bootstrapData: Accessor<KbBootstrapResponse | undefined>;
  activeDatabaseId: Accessor<string | undefined>;
  visibleTags: Accessor<readonly { name: string; count: number }[]>;
  deleteSmartGroupPending?: Accessor<boolean>;
  onDeleteSmartGroup?: (smartGroupId: string) => Promise<void> | void;
}

function useContextNavigationModel(): KbNavigationTreeModel {
  const kb = useKb();
  const deleteSmartGroup = useDeleteKbSmartGroupMutation();

  const onDeleteSmartGroup = async (smartGroupId: string) => {
    const current = kb.scope();
    const wasActive =
      current.kind === 'smartGroup' && current.smartGroupId === smartGroupId;
    try {
      await deleteSmartGroup.mutateAsync(smartGroupId);
      if (wasActive) {
        kb.selectScope({ kind: 'inbox' });
      }
    } catch {
      await invalidateKbAll();
      toast.failure(t('kb.saveError'));
    }
  };

  return {
    scope: kb.scope,
    selectScope: kb.selectScope,
    setMobileNavOpen: kb.setMobileNavOpen,
    setDialog: kb.setDialog,
    bootstrapData: () => kb.bootstrapQuery.data,
    activeDatabaseId: kb.activeDatabaseId,
    visibleTags: kb.visibleTags,
    deleteSmartGroupPending: () => deleteSmartGroup.isPending,
    onDeleteSmartGroup,
  };
}

export function KbNavigationTree(props: {
  class?: string;
  model?: KbNavigationTreeModel;
}) {
  const nav = props.model ?? useContextNavigationModel();

  const isInboxActive = () => nav.scope().kind === 'inbox';
  const isDatabaseActive = (id: string) => {
    const s = nav.scope();
    return s.kind === 'database' && s.databaseId === id;
  };
  const isGroupActive = (groupId: string) => {
    const s = nav.scope();
    return s.kind === 'group' && s.groupId === groupId;
  };
  const isSmartGroupActive = (id: string) => {
    const s = nav.scope();
    return s.kind === 'smartGroup' && s.smartGroupId === id;
  };
  const isTagActive = (tagName: string) => {
    const s = nav.scope();
    return s.kind === 'tag' && s.tagName === tagName;
  };

  return (
    <nav
      aria-label={t('kb.navigationTitle')}
      class={cn(
        'flex h-full flex-col gap-4 overflow-y-auto px-2.5 py-3 text-xs select-none',
        props.class
      )}
    >
      {/* Global Universal Inbox */}
      <div>
        <button
          type="button"
          data-testid="kb-nav-inbox"
          aria-current={isInboxActive() ? 'true' : undefined}
          onClick={() => nav.selectScope({ kind: 'inbox' })}
          class={cn(
            'flex w-full items-center justify-between gap-2 rounded-md px-2 py-1.5 text-left outline-accent/70 transition-colors focus-visible:outline-2 focus-visible:-outline-offset-2',
            isInboxActive()
              ? 'bg-active font-medium text-ink'
              : 'text-ink-muted hover:bg-hover hover:text-ink'
          )}
        >
          <span class="flex min-w-0 items-center gap-2">
            <TrayIcon class="size-4 shrink-0" />
            <span class="truncate">{t('kb.navInbox')}</span>
          </span>
          <Badge size="sm" variant="secondary" data-testid="kb-inbox-count">
            {nav.bootstrapData()?.inboxCount ?? 0}
          </Badge>
        </button>
      </div>

      {/* Databases & Nested Groups */}
      <div class="flex flex-col gap-1">
        <div class="flex items-center justify-between px-2">
          <span class="text-[11px] font-medium uppercase tracking-wider text-ink-muted">
            {t('kb.navDatabases')}
          </span>
          <Button
            size="icon-xs"
            variant="ghost"
            aria-label={t('kb.navNewDatabase')}
            data-testid="kb-new-database-btn"
            onClick={() => {
              nav.setMobileNavOpen(false);
              nav.setDialog({ kind: 'new-database' });
            }}
          >
            <PlusIcon class="size-3.5" />
          </Button>
        </div>

        <Show when={nav.bootstrapData()}>
          {(boot) => (
            <For each={boot().databases}>
              {(database) => {
                const dbGroups = () =>
                  boot().groups.filter(
                    (group) =>
                      group.kbDatabaseId === database.id && !group.isInboxGroup
                  );
                const dbGroupIds = () =>
                  new Set(dbGroups().map((group) => group.projectId));
                const rootGroups = () =>
                  dbGroups().filter(
                    (group) =>
                      !group.parentProjectId ||
                      !dbGroupIds().has(group.parentProjectId)
                  );
                const childGroups = (parentId: string) =>
                  dbGroups().filter(
                    (group) => group.parentProjectId === parentId
                  );

                const renderGroupNode = (
                  group: KbGroup,
                  depth: number
                ): JSX.Element => (
                  <div class="flex flex-col gap-0.5">
                    <div class="group flex items-center gap-1">
                      <button
                        type="button"
                        data-testid={`kb-nav-group-${group.projectId}`}
                        aria-current={
                          isGroupActive(group.projectId) ? 'true' : undefined
                        }
                        style={{ 'padding-left': `${depth * 12 + 8}px` }}
                        onClick={() =>
                          nav.selectScope({
                            kind: 'group',
                            groupId: group.projectId,
                            databaseId: database.id,
                          })
                        }
                        class={cn(
                          'flex min-w-0 flex-1 items-center justify-between gap-2 rounded-md pr-2 py-1 text-left outline-accent/70 transition-colors focus-visible:outline-2 focus-visible:-outline-offset-2',
                          isGroupActive(group.projectId)
                            ? 'bg-active font-medium text-ink'
                            : 'text-ink-muted hover:bg-hover hover:text-ink'
                        )}
                      >
                        <span class="flex min-w-0 items-center gap-1.5">
                          <FolderSimpleIcon class="size-3.5 shrink-0" />
                          <span class="truncate">{group.name}</span>
                        </span>
                        <span class="text-[11px] tabular-nums text-ink-muted">
                          {group.recordCount}
                        </span>
                      </button>
                      <Button
                        size="icon-xs"
                        variant="ghost"
                        aria-label={t('kb.navNewSubgroupFor', {
                          group: group.name,
                        })}
                        data-testid={`kb-new-subgroup-${group.projectId}`}
                        onClick={() => {
                          nav.setMobileNavOpen(false);
                          nav.setDialog({
                            kind: 'new-group',
                            databaseId: database.id,
                            parentGroupId: group.projectId,
                            parentGroupName: group.name,
                          });
                        }}
                      >
                        <PlusIcon class="size-3" />
                      </Button>
                    </div>
                    <For each={childGroups(group.projectId)}>
                      {(child) => renderGroupNode(child, depth + 1)}
                    </For>
                  </div>
                );

                return (
                  <div class="flex flex-col gap-0.5">
                    <div class="group flex items-center gap-1">
                      <button
                        type="button"
                        data-testid={`kb-nav-db-${database.id}`}
                        aria-current={
                          isDatabaseActive(database.id) ? 'true' : undefined
                        }
                        onClick={() =>
                          nav.selectScope({
                            kind: 'database',
                            databaseId: database.id,
                          })
                        }
                        class={cn(
                          'flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1 text-left outline-accent/70 transition-colors focus-visible:outline-2 focus-visible:-outline-offset-2',
                          isDatabaseActive(database.id)
                            ? 'bg-active font-medium text-ink'
                            : 'text-ink-muted hover:bg-hover hover:text-ink'
                        )}
                      >
                        <BooksIcon class="size-3.5 shrink-0" />
                        <span class="truncate">
                          {kbDatabaseLabel(database)}
                        </span>
                      </button>
                      <Button
                        size="icon-xs"
                        variant="ghost"
                        aria-label={`${t('kb.navManageSmartRules')}: ${kbDatabaseLabel(database)}`}
                        data-testid={`kb-smart-rules-btn-${database.id}`}
                        onClick={() => {
                          nav.setMobileNavOpen(false);
                          nav.setDialog({
                            kind: 'smart-rules',
                            databaseId: database.id,
                          });
                        }}
                      >
                        <SparkleIcon class="size-3" />
                      </Button>
                      <Button
                        size="icon-xs"
                        variant="ghost"
                        aria-label={t('kb.navNewGroup')}
                        data-testid={`kb-new-group-${database.id}`}
                        onClick={() => {
                          nav.setMobileNavOpen(false);
                          nav.setDialog({
                            kind: 'new-group',
                            databaseId: database.id,
                          });
                        }}
                      >
                        <PlusIcon class="size-3" />
                      </Button>
                    </div>

                    <div class="flex flex-col gap-0.5 pl-3">
                      <For each={rootGroups()}>
                        {(group) => renderGroupNode(group, 0)}
                      </For>
                    </div>
                  </div>
                );
              }}
            </For>
          )}
        </Show>
      </div>

      {/* Smart Groups with live match counts */}
      <div class="flex flex-col gap-1">
        <div class="flex items-center justify-between px-2">
          <span class="text-[11px] font-medium uppercase tracking-wider text-ink-muted">
            {t('kb.navSmartGroups')}
          </span>
          <Button
            size="icon-xs"
            variant="ghost"
            aria-label={t('kb.navNewSmartGroup')}
            data-testid="kb-new-smart-group-btn"
            onClick={() => {
              nav.setMobileNavOpen(false);
              nav.setDialog({ kind: 'new-smart-group' });
            }}
          >
            <PlusIcon class="size-3.5" />
          </Button>
        </div>

        <Show when={nav.bootstrapData()}>
          {(boot) => (
            <For each={boot().smartGroups}>
              {(smartGroup) => (
                <div class="group flex items-center gap-1">
                  <button
                    type="button"
                    data-testid={`kb-nav-smart-group-${smartGroup.id}`}
                    aria-current={
                      isSmartGroupActive(smartGroup.id) ? 'true' : undefined
                    }
                    onClick={() =>
                      nav.selectScope({
                        kind: 'smartGroup',
                        smartGroupId: smartGroup.id,
                      })
                    }
                    class={cn(
                      'flex min-w-0 flex-1 items-center justify-between gap-2 rounded-md px-2 py-1 text-left outline-accent/70 transition-colors focus-visible:outline-2 focus-visible:-outline-offset-2',
                      isSmartGroupActive(smartGroup.id)
                        ? 'bg-active font-medium text-ink'
                        : 'text-ink-muted hover:bg-hover hover:text-ink'
                    )}
                  >
                    <span class="flex min-w-0 items-center gap-1.5">
                      <FunnelIcon class="size-3.5 shrink-0" />
                      <span class="truncate">{smartGroup.name}</span>
                    </span>
                    <Badge
                      size="sm"
                      variant="secondary"
                      data-testid={`kb-smart-group-count-${smartGroup.id}`}
                    >
                      {smartGroup.matchCount}
                    </Badge>
                  </button>
                  <Button
                    size="icon-xs"
                    variant="ghost"
                    aria-label={t('kb.actionEditSmartGroup')}
                    data-testid={`kb-edit-smart-group-${smartGroup.id}`}
                    onClick={() => {
                      nav.setMobileNavOpen(false);
                      nav.setDialog({ kind: 'edit-smart-group', smartGroup });
                    }}
                  >
                    <PencilSimpleIcon class="size-3" />
                  </Button>
                  <Button
                    size="icon-xs"
                    variant="ghost"
                    aria-label={t('kb.actionDeleteSmartGroup')}
                    data-testid={`kb-delete-smart-group-${smartGroup.id}`}
                    disabled={nav.deleteSmartGroupPending?.() ?? false}
                    onClick={() => {
                      const handler = nav.onDeleteSmartGroup;
                      if (handler) {
                        fireAndForget(
                          Promise.resolve(handler(smartGroup.id)),
                          'kb'
                        );
                      }
                    }}
                  >
                    <TrashIcon class="size-3" />
                  </Button>
                </div>
              )}
            </For>
          )}
        </Show>

        <Show when={nav.activeDatabaseId()}>
          {(activeDbId) => (
            <button
              type="button"
              data-testid="kb-nav-manage-smart-rules"
              onClick={() => {
                nav.setMobileNavOpen(false);
                nav.setDialog({
                  kind: 'smart-rules',
                  databaseId: activeDbId(),
                });
              }}
              class="flex w-full items-center gap-1.5 rounded-md px-2 py-1 text-left text-ink-muted transition-colors hover:bg-hover hover:text-ink"
            >
              <SparkleIcon class="size-3.5 shrink-0" />
              <span class="truncate">{t('kb.navManageSmartRules')}</span>
            </button>
          )}
        </Show>
      </div>

      <Show when={isDesktopPlatform()}>
        <KbLocalFolders />
      </Show>

      {/* Database-wide Tags */}
      <div class="flex flex-col gap-1">
        <span class="px-2 text-[11px] font-medium uppercase tracking-wider text-ink-muted">
          {t('kb.navTags')}
        </span>
        <Show
          when={nav.visibleTags().length > 0}
          fallback={
            <p class="px-2 py-1 text-[11px] text-ink-muted">
              {t('kb.navAllTagsEmpty')}
            </p>
          }
        >
          <div class="flex flex-col gap-0.5">
            <For each={nav.visibleTags()}>
              {(tag) => (
                <button
                  type="button"
                  data-testid={`kb-nav-tag-${tag.name}`}
                  aria-current={isTagActive(tag.name) ? 'true' : undefined}
                  onClick={() =>
                    nav.selectScope({ kind: 'tag', tagName: tag.name })
                  }
                  class={cn(
                    'flex w-full items-center justify-between gap-2 rounded-md px-2 py-1 text-left outline-accent/70 transition-colors focus-visible:outline-2 focus-visible:-outline-offset-2',
                    isTagActive(tag.name)
                      ? 'bg-active font-medium text-ink'
                      : 'text-ink-muted hover:bg-hover hover:text-ink'
                  )}
                >
                  <span class="flex min-w-0 items-center gap-1.5">
                    <TagIcon class="size-3.5 shrink-0" />
                    <span class="truncate">{tag.name}</span>
                  </span>
                  <span
                    data-testid={`kb-nav-tag-count-${tag.name}`}
                    class="text-[11px] tabular-nums text-ink-muted"
                  >
                    {tag.count}
                  </span>
                </button>
              )}
            </For>
          </div>
        </Show>
      </div>
    </nav>
  );
}
