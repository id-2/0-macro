import { formatLocale, t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import ArrowLeftIcon from '@icon/system/regular/arrow-left.svg';
import ArrowSquareOutIcon from '@icon/system/regular/arrow-square-out.svg';
import CopyIcon from '@icon/system/regular/copy.svg';
import LinkIcon from '@icon/system/regular/link.svg';
import SparkleIcon from '@icon/system/regular/sparkle.svg';
import TagIcon from '@icon/system/regular/tag.svg';
import type { KbClassifyResponse } from '@service-storage/generated/schemas/kbClassifyResponse';
import { useNavigate } from '@solidjs/router';
import {
  Badge,
  Button,
  EmptyStatePanel,
  Input,
  type TabOption,
  Tabs,
} from '@ui';
import { Skeleton } from '@ui/components/Skeleton';
import { createSignal, For, Match, Show, Switch } from 'solid-js';
import { match } from 'ts-pattern';
import { type KbInspectorTab, useKb } from '../context/KbContext';
import { formatByteSize } from '../core/kb-uri';
import {
  useAddKbReplicantMutation,
  useClassifyKbRecordMutation,
  useKbRecordBlobQuery,
  useRemoveKbReplicantMutation,
  useUpdateKbRecordMutation,
  useUpdateKbRecordTagsMutation,
} from '../queries/use-kb';
import { KbClassifyPanel } from './KbClassifyPanel';
import { KbReplicantsControl } from './KbReplicantsControl';
import { KbRichPreview } from './KbRichPreview';

export function KbInspectorPane() {
  const kb = useKb();
  const navigate = useNavigate();
  const updateRecord = useUpdateKbRecordMutation();
  const updateTags = useUpdateKbRecordTagsMutation();
  const addReplicant = useAddKbReplicantMutation();
  const removeReplicant = useRemoveKbReplicantMutation();
  const classifyRecord = useClassifyKbRecordMutation();

  const blobQuery = useKbRecordBlobQuery(
    kb.selectedRecordId,
    () =>
      kb.inspectorTab() === 'preview' && Boolean(kb.detailQuery.data?.uploaded)
  );

  const [newTagInput, setNewTagInput] = createSignal('');
  const [tagScope, setTagScope] = createSignal<'user' | 'team'>('user');
  const [classifyState, setClassifyState] = createSignal<
    { recordId: string; response: KbClassifyResponse } | undefined
  >(undefined);

  const dateTimeFormatter = () =>
    new Intl.DateTimeFormat(formatLocale(), {
      dateStyle: 'medium',
      timeStyle: 'short',
    });

  const tabs = (): TabOption<KbInspectorTab>[] => [
    { value: 'info', label: t('kb.inspectorTabInfo') },
    { value: 'preview', label: t('kb.inspectorTabPreview') },
    { value: 'links', label: t('kb.inspectorTabLinks') },
    { value: 'seeAlso', label: t('kb.inspectorTabSeeAlso') },
    { value: 'tags', label: t('kb.inspectorTabTags') },
  ];

  const isMutating = () =>
    updateRecord.isPending ||
    updateTags.isPending ||
    addReplicant.isPending ||
    removeReplicant.isPending;

  const handleAddTag = async (recordId: string) => {
    const tagName = newTagInput().trim();
    if (!tagName || updateTags.isPending) return;
    try {
      await updateTags.mutateAsync({
        id: recordId,
        body: { add: [tagName], scope: tagScope() },
      });
      setNewTagInput('');
    } catch {
      toast.failure(t('kb.saveError'));
    }
  };

  const handleApplySuggestedTag = async (recordId: string, tagName: string) => {
    if (updateTags.isPending) return;
    try {
      await updateTags.mutateAsync({
        id: recordId,
        body: { add: [tagName], scope: tagScope() },
      });
      const current = classifyState();
      if (current && current.recordId === recordId) {
        setClassifyState({
          recordId,
          response: {
            ...current.response,
            suggestedTags: current.response.suggestedTags.filter(
              (item) => item.name.toLowerCase() !== tagName.toLowerCase()
            ),
          },
        });
      }
    } catch {
      toast.failure(t('kb.saveError'));
    }
  };

  const handleRemoveTag = async (recordId: string, tagName: string) => {
    if (updateTags.isPending) return;
    try {
      await updateTags.mutateAsync({
        id: recordId,
        body: { remove: [tagName], scope: tagScope() },
      });
    } catch {
      toast.failure(t('kb.saveError'));
    }
  };

  const handleUpdateRecord = async (
    id: string,
    body: Parameters<typeof updateRecord.mutateAsync>[0]['body']
  ) => {
    if (updateRecord.isPending) return;
    try {
      await updateRecord.mutateAsync({ id, body });
    } catch {
      toast.failure(t('kb.saveError'));
    }
  };

  const handleAddReplicant = async (recordId: string, groupId: string) => {
    if (addReplicant.isPending) return;
    try {
      await addReplicant.mutateAsync({
        id: recordId,
        body: { groupId },
      });
    } catch {
      toast.failure(t('kb.saveError'));
    }
  };

  const handleRemoveReplicant = async (recordId: string, groupId: string) => {
    if (removeReplicant.isPending) return;
    try {
      await removeReplicant.mutateAsync({ id: recordId, groupId });
    } catch {
      toast.failure(t('kb.saveError'));
    }
  };

  const handleClassify = async (recordId: string) => {
    if (classifyRecord.isPending) return;
    try {
      const response = await classifyRecord.mutateAsync(recordId);
      setClassifyState({ recordId, response });
    } catch {
      toast.failure(t('kb.loadError'));
    }
  };

  return (
    <div
      class="flex h-full min-h-0 flex-col bg-surface"
      data-testid="kb-inspector-pane"
    >
      <Show
        when={kb.selectedRecordId()}
        fallback={
          <div class="flex flex-1 items-center justify-center p-4">
            <EmptyStatePanel
              title={t('kb.inspectorNoSelection')}
              description={t('kb.inspectorNoSelectionDescription')}
            />
          </div>
        }
      >
        <Switch>
          <Match when={kb.detailQuery.isPending && !kb.detailQuery.data}>
            <div class="flex h-full min-h-0 flex-col">
              <div class="flex items-center border-b border-edge-subtle px-3 py-2 lg:hidden">
                <Button
                  size="icon-sm"
                  variant="ghost"
                  aria-label={t('kb.backToList')}
                  data-testid="kb-mobile-back-to-list"
                  onClick={() => kb.selectRecord(undefined)}
                >
                  <ArrowLeftIcon class="size-4" />
                </Button>
              </div>
              <Skeleton.Root
                label={t('common.loading')}
                class="flex flex-col gap-3 p-4"
              >
                <Skeleton.Box class="h-10 w-full" />
                <Skeleton.Box class="h-28 w-full" />
                <Skeleton.Box class="h-28 w-full" />
              </Skeleton.Root>
            </div>
          </Match>

          <Match when={kb.detailQuery.isError && !kb.detailQuery.data}>
            <div class="flex h-full min-h-0 flex-col">
              <div class="flex items-center border-b border-edge-subtle px-3 py-2 lg:hidden">
                <Button
                  size="icon-sm"
                  variant="ghost"
                  aria-label={t('kb.backToList')}
                  data-testid="kb-mobile-back-to-list"
                  onClick={() => kb.selectRecord(undefined)}
                >
                  <ArrowLeftIcon class="size-4" />
                </Button>
              </div>
              <div class="flex flex-1 items-center justify-center p-4">
                <EmptyStatePanel
                  title={t('kb.loadError')}
                  primaryAction={{
                    label: t('kb.retry'),
                    onClick: () =>
                      fireAndForget(kb.detailQuery.refetch(), 'kb'),
                  }}
                />
              </div>
            </div>
          </Match>

          <Match when={kb.detailQuery.data}>
            {(detail) => {
              const groupsForDb = () =>
                (kb.bootstrapQuery.data?.groups ?? []).filter(
                  (g) =>
                    g.kbDatabaseId === detail().kbDatabaseId && !g.isInboxGroup
                );
              const activeClassify = () => {
                const state = classifyState();
                return state && state.recordId === detail().id
                  ? state.response
                  : undefined;
              };

              return (
                <div class="flex h-full min-h-0 flex-col">
                  {/* Top Bar */}
                  <div class="flex items-center justify-between gap-2 border-b border-edge-subtle px-3 py-2">
                    <div class="flex min-w-0 items-center gap-2">
                      <Button
                        size="icon-sm"
                        variant="ghost"
                        class="lg:hidden"
                        aria-label={t('kb.backToList')}
                        data-testid="kb-mobile-back-to-list"
                        onClick={() => kb.selectRecord(undefined)}
                      >
                        <ArrowLeftIcon class="size-4" />
                      </Button>
                      <div class="min-w-0">
                        <div class="flex items-center gap-1.5">
                          <h2
                            class="truncate text-sm font-semibold text-ink"
                            data-testid="kb-inspector-title"
                          >
                            {detail().name}
                          </h2>
                          <Show when={detail().isReplicant}>
                            <Badge
                              size="sm"
                              variant="accent"
                              data-testid="kb-inspector-replicant-badge"
                            >
                              {t('kb.badgeReplicant')}
                            </Badge>
                          </Show>
                        </div>
                        <p
                          class="truncate font-mono text-[11px] text-ink-muted"
                          data-testid="kb-inspector-uri"
                        >
                          {detail().uri}
                        </p>
                      </div>
                    </div>

                    <Button
                      size="xs"
                      variant="secondary"
                      data-testid="kb-copy-item-link-btn"
                      onClick={() => kb.copyRecordUri(detail().id)}
                    >
                      <CopyIcon class="size-3.5" />
                      <span>{t('kb.actionCopyItemLink')}</span>
                    </Button>
                  </div>

                  {/* Inspector Tabs */}
                  <div class="border-b border-edge-subtle px-3 py-2">
                    <Tabs
                      aria-label={t('kb.inspectorTabsLabel')}
                      options={tabs()}
                      value={kb.inspectorTab()}
                      onChange={kb.setInspectorTab}
                      size="sm"
                      wrap
                    />
                  </div>

                  {/* Tab Body */}
                  <div class="min-h-0 flex-1 overflow-y-auto p-3 text-xs">
                    {match(kb.inspectorTab())
                      .with('info', () => (
                        <div class="flex flex-col gap-3">
                          <dl class="grid grid-cols-[110px_1fr] gap-y-2 text-xs">
                            <dt class="text-ink-muted">
                              {t('kb.inspectorFileTypeLabel')}
                            </dt>
                            <dd class="font-medium uppercase text-ink">
                              {detail().fileType}
                            </dd>

                            <dt class="text-ink-muted">
                              {t('kb.inspectorInboxStateLabel')}
                            </dt>
                            <dd class="text-ink">{detail().inboxState}</dd>

                            <dt class="text-ink-muted">
                              {t('kb.inspectorCaptureSourceLabel')}
                            </dt>
                            <dd class="text-ink">{detail().captureSource}</dd>

                            <dt class="text-ink-muted">
                              {t('kb.inspectorSizeLabel')}
                            </dt>
                            <dd class="text-ink">
                              {formatByteSize(detail().byteSize)}
                            </dd>

                            <Show when={detail().sourceUrl}>
                              {(url) => (
                                <>
                                  <dt class="text-ink-muted">
                                    {t('kb.inspectorSourceUrlLabel')}
                                  </dt>
                                  <dd class="truncate text-accent">{url()}</dd>
                                </>
                              )}
                            </Show>

                            <Show when={detail().sourceObjectId}>
                              {(objectId) => (
                                <>
                                  <dt class="text-ink-muted">
                                    {t('kb.inspectorSourceBlockLabel')}
                                  </dt>
                                  <dd>
                                    <Button
                                      size="xs"
                                      variant="secondary"
                                      data-testid="kb-open-source-block"
                                      onClick={() =>
                                        navigate(`/block/${objectId()}`)
                                      }
                                    >
                                      <ArrowSquareOutIcon class="size-3.5" />
                                      <span>
                                        {t('kb.inspectorSourceBlockOpen')}
                                      </span>
                                    </Button>
                                  </dd>
                                </>
                              )}
                            </Show>

                            <dt class="text-ink-muted">
                              {t('kb.inspectorShaLabel')}
                            </dt>
                            <dd class="truncate font-mono text-[11px] text-ink-extra-muted">
                              {detail().contentSha256 ?? '-'}
                            </dd>

                            <dt class="text-ink-muted">
                              {t('kb.inspectorCreatedLabel')}
                            </dt>
                            <dd class="text-ink">
                              {dateTimeFormatter().format(
                                new Date(detail().createdAt)
                              )}
                            </dd>

                            <dt class="text-ink-muted">
                              {t('kb.inspectorUpdatedLabel')}
                            </dt>
                            <dd class="text-ink">
                              {dateTimeFormatter().format(
                                new Date(detail().updatedAt)
                              )}
                            </dd>
                          </dl>

                          <div class="flex flex-col gap-1.5 border-t border-edge-subtle pt-3">
                            <label class="text-[11px] font-medium text-ink-muted">
                              {t('kb.actionFileToGroup')}
                            </label>
                            <div class="flex flex-wrap gap-1.5">
                              <For each={groupsForDb()}>
                                {(group) => (
                                  <Button
                                    size="xs"
                                    variant={
                                      detail().groupId === group.projectId
                                        ? 'primary'
                                        : 'secondary'
                                    }
                                    disabled={isMutating()}
                                    data-testid={`kb-file-to-group-${group.projectId}`}
                                    onClick={() =>
                                      fireAndForget(
                                        handleUpdateRecord(detail().id, {
                                          groupId: group.projectId,
                                          inboxState: 'filed',
                                        }),
                                        'kb'
                                      )
                                    }
                                  >
                                    {group.name}
                                  </Button>
                                )}
                              </For>
                              <Show when={detail().groupId}>
                                <Button
                                  size="xs"
                                  variant="ghost"
                                  disabled={isMutating()}
                                  data-testid="kb-move-to-inbox-btn"
                                  onClick={() =>
                                    fireAndForget(
                                      handleUpdateRecord(detail().id, {
                                        clearGroup: true,
                                        inboxState: 'inbox',
                                      }),
                                      'kb'
                                    )
                                  }
                                >
                                  {t('kb.actionMoveToInbox')}
                                </Button>
                              </Show>
                            </div>
                          </div>

                          <KbReplicantsControl
                            databaseId={detail().kbDatabaseId}
                            primaryGroupId={detail().groupId}
                            replicantGroupIds={detail().replicantGroupIds ?? []}
                            groups={kb.bootstrapQuery.data?.groups ?? []}
                            disabled={isMutating()}
                            onAddReplicant={(groupId) =>
                              fireAndForget(
                                handleAddReplicant(detail().id, groupId),
                                'kb'
                              )
                            }
                            onRemoveReplicant={(groupId) =>
                              fireAndForget(
                                handleRemoveReplicant(detail().id, groupId),
                                'kb'
                              )
                            }
                            onRevealGroup={(groupId) =>
                              kb.revealInGroup(groupId, detail().id)
                            }
                          />

                          <KbClassifyPanel
                            suggestedGroups={activeClassify()?.suggestedGroups}
                            suggestedTags={activeClassify()?.suggestedTags}
                            hasLoaded={Boolean(activeClassify())}
                            isClassifying={classifyRecord.isPending}
                            isMutating={isMutating()}
                            onRunClassify={() =>
                              fireAndForget(handleClassify(detail().id), 'kb')
                            }
                            onMoveToGroup={(groupId) =>
                              fireAndForget(
                                handleUpdateRecord(detail().id, {
                                  groupId,
                                  inboxState: 'filed',
                                }),
                                'kb'
                              )
                            }
                            onReplicateToGroup={(groupId) =>
                              fireAndForget(
                                handleAddReplicant(detail().id, groupId),
                                'kb'
                              )
                            }
                            onApplyTag={(tagName) =>
                              fireAndForget(
                                handleApplySuggestedTag(detail().id, tagName),
                                'kb'
                              )
                            }
                          />
                        </div>
                      ))
                      .with('preview', () => (
                        <KbRichPreview
                          recordId={detail().id}
                          fileName={detail().name}
                          fileType={detail().fileType}
                          mimeType={detail().mimeType}
                          uploaded={detail().uploaded}
                          extractedText={detail().extractedText}
                          emlHeaders={detail().emlHeaders}
                          blobBytes={blobQuery.data ?? null}
                          blobPending={
                            Boolean(detail().uploaded) &&
                            blobQuery.isPending &&
                            !blobQuery.data
                          }
                          blobError={blobQuery.isError}
                          onOpenKbRecord={(id) => kb.selectRecord(id)}
                        />
                      ))
                      .with('links', () => (
                        <div
                          class="flex flex-col gap-4"
                          data-testid="kb-links-content"
                        >
                          <div class="rounded-md border border-edge-subtle p-2.5">
                            <div class="mb-1 text-[11px] font-medium text-ink-muted">
                              {t('kb.inspectorItemLinkLabel')}
                            </div>
                            <div class="flex items-center justify-between gap-2">
                              <code class="truncate font-mono text-[11px] text-ink">
                                {detail().uri}
                              </code>
                              <Button
                                size="xs"
                                variant="secondary"
                                onClick={() => kb.copyRecordUri(detail().id)}
                              >
                                {t('kb.actionCopyItemLink')}
                              </Button>
                            </div>
                          </div>

                          <div>
                            <h3 class="mb-1.5 text-[11px] font-medium uppercase tracking-wider text-ink-extra-muted">
                              {t('kb.inspectorOutboundLinks')}
                            </h3>
                            <Show
                              when={detail().outboundLinks.length > 0}
                              fallback={
                                <p class="text-ink-muted">
                                  {t('kb.inspectorNoLinks')}
                                </p>
                              }
                            >
                              <div class="flex flex-col gap-1">
                                <For each={detail().outboundLinks}>
                                  {(link) => (
                                    <button
                                      type="button"
                                      onClick={() =>
                                        kb.selectRecord(link.entityId)
                                      }
                                      class="flex items-center gap-2 rounded-md px-2 py-1 text-left hover:bg-surface-hover"
                                    >
                                      <LinkIcon class="size-3.5 text-ink-muted" />
                                      <span class="truncate text-ink">
                                        {link.name}
                                      </span>
                                    </button>
                                  )}
                                </For>
                              </div>
                            </Show>
                          </div>

                          <div>
                            <h3 class="mb-1.5 text-[11px] font-medium uppercase tracking-wider text-ink-extra-muted">
                              {t('kb.inspectorInboundLinks')}
                            </h3>
                            <Show
                              when={detail().inboundLinks.length > 0}
                              fallback={
                                <p class="text-ink-muted">
                                  {t('kb.inspectorNoLinks')}
                                </p>
                              }
                            >
                              <div class="flex flex-col gap-1">
                                <For each={detail().inboundLinks}>
                                  {(link) => (
                                    <Show
                                      when={link.entityType === 'document'}
                                      fallback={
                                        <div class="flex items-center gap-2 rounded-md px-2 py-1 text-left text-ink-muted">
                                          <LinkIcon class="size-3.5 shrink-0 text-ink-muted" />
                                          <span class="truncate">
                                            {link.name}
                                          </span>
                                        </div>
                                      }
                                    >
                                      <button
                                        type="button"
                                        onClick={() =>
                                          kb.selectRecord(link.entityId)
                                        }
                                        class="flex items-center gap-2 rounded-md px-2 py-1 text-left hover:bg-surface-hover"
                                      >
                                        <LinkIcon class="size-3.5 text-ink-muted" />
                                        <span class="truncate text-ink">
                                          {link.name}
                                        </span>
                                      </button>
                                    </Show>
                                  )}
                                </For>
                              </div>
                            </Show>
                          </div>
                        </div>
                      ))
                      .with('seeAlso', () => (
                        <div
                          class="flex flex-col gap-1.5"
                          data-testid="kb-seealso-content"
                        >
                          <Show
                            when={detail().seeAlso.length > 0}
                            fallback={
                              <p class="text-ink-muted">
                                {t('kb.inspectorNoSeeAlso')}
                              </p>
                            }
                          >
                            <For each={detail().seeAlso}>
                              {(item) => (
                                <button
                                  type="button"
                                  data-testid={`kb-seealso-item-${item.id}`}
                                  onClick={() => kb.selectRecord(item.id)}
                                  class="flex items-center justify-between gap-2 rounded-md border border-edge-subtle px-2.5 py-2 text-left hover:bg-surface-hover"
                                >
                                  <span class="flex min-w-0 items-center gap-2">
                                    <SparkleIcon class="size-3.5 shrink-0 text-accent" />
                                    <span class="truncate font-medium text-ink">
                                      {item.name}
                                    </span>
                                    <Badge size="sm" variant="secondary">
                                      {item.fileType.toUpperCase()}
                                    </Badge>
                                  </span>
                                  <span class="shrink-0 tabular-nums text-[11px] text-ink-muted">
                                    {item.rank.toFixed(2)}
                                  </span>
                                </button>
                              )}
                            </For>
                          </Show>
                        </div>
                      ))
                      .with('tags', () => (
                        <div
                          class="flex flex-col gap-3"
                          data-testid="kb-tags-content"
                        >
                          <div class="flex items-center gap-1.5">
                            <Button
                              size="xs"
                              variant={
                                tagScope() === 'user' ? 'primary' : 'ghost'
                              }
                              onClick={() => setTagScope('user')}
                            >
                              {t('kb.inspectorUserScopeLabel')}
                            </Button>
                            <Button
                              size="xs"
                              variant={
                                tagScope() === 'team' ? 'primary' : 'ghost'
                              }
                              onClick={() => setTagScope('team')}
                            >
                              {t('kb.inspectorTeamScopeLabel')}
                            </Button>
                          </div>

                          <form
                            class="flex items-center gap-2"
                            onSubmit={(e) => {
                              e.preventDefault();
                              fireAndForget(handleAddTag(detail().id), 'kb');
                            }}
                          >
                            <Input
                              value={newTagInput()}
                              placeholder={t('kb.inspectorTagInputPlaceholder')}
                              data-testid="kb-tag-input"
                              onInput={(e) =>
                                setNewTagInput(e.currentTarget.value)
                              }
                            />
                            <Button
                              type="submit"
                              size="sm"
                              variant="secondary"
                              data-testid="kb-add-tag-btn"
                              disabled={updateTags.isPending}
                            >
                              {t('kb.actionAddTag')}
                            </Button>
                          </form>

                          <Show
                            when={detail().tags.length > 0}
                            fallback={
                              <p class="text-ink-muted">
                                {t('kb.inspectorNoTagsApplied')}
                              </p>
                            }
                          >
                            <div class="flex flex-wrap gap-1.5">
                              <For each={detail().tags}>
                                {(tag) => (
                                  <Badge
                                    variant="accent"
                                    data-testid={`kb-tag-badge-${tag.name}`}
                                    class="gap-1"
                                  >
                                    <TagIcon class="size-3" />
                                    <span>{tag.name}</span>
                                    <button
                                      type="button"
                                      aria-label={t('kb.actionRemoveTag', {
                                        tag: tag.name,
                                      })}
                                      disabled={updateTags.isPending}
                                      onClick={() =>
                                        fireAndForget(
                                          handleRemoveTag(
                                            detail().id,
                                            tag.name
                                          ),
                                          'kb'
                                        )
                                      }
                                      class="ml-0.5 hover:text-ink"
                                    >
                                      ×
                                    </button>
                                  </Badge>
                                )}
                              </For>
                            </div>
                          </Show>
                        </div>
                      ))
                      .exhaustive()}
                  </div>
                </div>
              );
            }}
          </Match>
        </Switch>
      </Show>
    </div>
  );
}
