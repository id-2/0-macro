import { useSchedulesQuery } from '@app/features/routines/queries/schedules';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { useUserId } from '@core/context/user';
import { isMobile } from '@core/mobile/isMobile';
import { fireAndForget } from '@core/util/fireAndForget';
import { thrownResultErrorHasCode } from '@core/util/result';
import type { InboxState } from '@service-storage/generated/schemas/inboxState';
import { Button, cn, Dialog, Input } from '@ui';
import {
  createEffect,
  createMemo,
  createSignal,
  createUniqueId,
  For,
  Match,
  Show,
  Switch,
} from 'solid-js';
import { match } from 'ts-pattern';
import { useKb } from '../context/KbContext';
import { parseCommaList } from '../core/file-capture';
import {
  captureScenario,
  type UrlCaptureSourceKind,
} from '../core/source-capture';
import {
  useCaptureKbSourceMutation,
  useCreateKbDatabaseMutation,
  useCreateKbGroupMutation,
  useCreateKbRecordMutation,
  useCreateKbSmartGroupMutation,
  useCreateKbSmartRuleMutation,
  useDeleteKbSmartRuleMutation,
  useKbSmartRulesQuery,
  useRunKbSmartRuleMutation,
  useUpdateKbSmartGroupMutation,
  useUpdateKbSmartRuleMutation,
} from '../queries/use-kb';
import { KbSmartRulesManager } from './KbSmartRulesManager';

export function KbDialogs() {
  const kb = useKb();

  const createDb = useCreateKbDatabaseMutation();
  const createGroup = useCreateKbGroupMutation();
  const createRecord = useCreateKbRecordMutation();
  const captureSource = useCaptureKbSourceMutation();
  const createSmartGroup = useCreateKbSmartGroupMutation();
  const updateSmartGroup = useUpdateKbSmartGroupMutation();
  const createSmartRule = useCreateKbSmartRuleMutation();
  const updateSmartRule = useUpdateKbSmartRuleMutation();
  const deleteSmartRule = useDeleteKbSmartRuleMutation();
  const runSmartRule = useRunKbSmartRuleMutation();

  const smartRulesDatabaseId = () => {
    const state = kb.dialog();
    return state.kind === 'smart-rules' ? state.databaseId : undefined;
  };
  const smartRulesQuery = useKbSmartRulesQuery(
    smartRulesDatabaseId,
    () => kb.dialog().kind === 'smart-rules'
  );
  // A rule starts its routine as the rule's creator, so offer only the
  // caller's own routines.
  const userId = useUserId();
  const schedulesQuery = useSchedulesQuery(
    () => kb.dialog().kind === 'smart-rules',
    false
  );
  const ownedRoutines = createMemo(() =>
    (schedulesQuery.data ?? []).flatMap((schedule) =>
      schedule.id && schedule.owner === userId()
        ? [{ id: schedule.id, name: schedule.name }]
        : []
    )
  );

  const [dbName, setDbName] = createSignal('');
  const [dbDesc, setDbDesc] = createSignal('');
  const [groupName, setGroupName] = createSignal('');
  const [capTitle, setCapTitle] = createSignal('');
  const [capUrl, setCapUrl] = createSignal('');
  const [capFormat, setCapFormat] = createSignal<
    'md' | 'html' | 'eml' | 'txt' | 'telegram'
  >('md');
  const [capContent, setCapContent] = createSignal('');
  const [capTags, setCapTags] = createSignal('');

  const [sgName, setSgName] = createSignal('');
  const [sgQuery, setSgQuery] = createSignal('');
  const [sgTags, setSgTags] = createSignal('');
  const [sgTypes, setSgTypes] = createSignal('');
  const [sgState, setSgState] = createSignal<InboxState | ''>('');
  const [submitting, setSubmitting] = createSignal(false);

  createEffect(() => {
    const state = kb.dialog();
    if (state.kind === 'new-group') {
      setGroupName('');
    } else if (state.kind === 'new-smart-group') {
      setSgName('');
      setSgQuery('');
      setSgTags('');
      setSgTypes('');
      setSgState('');
    } else if (state.kind === 'edit-smart-group') {
      const pred = state.smartGroup.config.predicate;
      setSgName(state.smartGroup.name);
      setSgQuery(pred?.query ?? '');
      setSgTags((pred?.tagNames ?? []).join(', '));
      setSgTypes((pred?.fileTypes ?? []).join(', '));
      setSgState(pred?.inboxState ?? '');
    }
  });

  const captureFormatLabelId = createUniqueId();

  const close = () => kb.setDialog({ kind: 'closed' });

  const submitCreateDatabase = async () => {
    const name = dbName().trim();
    if (!name || submitting()) return;
    const activeDialog = kb.dialog();
    setSubmitting(true);
    try {
      const created = await createDb.mutateAsync({
        name,
        description: dbDesc().trim(),
      });
      if (kb.dialog() === activeDialog) {
        kb.selectScope({ kind: 'database', databaseId: created.id });
        setDbName('');
        setDbDesc('');
        close();
      }
    } catch {
      toast.failure(t('kb.saveError'));
    } finally {
      setSubmitting(false);
    }
  };

  const submitCreateGroup = async (
    databaseId: string,
    parentGroupId?: string
  ) => {
    const name = groupName().trim();
    if (!name || submitting()) return;
    const activeDialog = kb.dialog();
    setSubmitting(true);
    try {
      const created = await createGroup.mutateAsync({
        databaseId,
        name,
        parentGroupId: parentGroupId ?? null,
      });
      if (kb.dialog() === activeDialog) {
        kb.selectScope({
          kind: 'group',
          groupId: created.projectId,
          databaseId: created.kbDatabaseId,
        });
        setGroupName('');
        close();
      }
    } catch {
      toast.failure(t('kb.saveError'));
    } finally {
      setSubmitting(false);
    }
  };

  const resetCapture = () => {
    setCapTitle('');
    setCapUrl('');
    setCapContent('');
    setCapTags('');
    close();
  };

  /**
   * Server-side capture: an inline Telegram export, or a URL with no pasted
   * content, which the backend fetches and turns into one or more records.
   */
  const submitSourceCapture = async (
    request:
      | { kind: 'telegram_export'; payload: string }
      | { kind: UrlCaptureSourceKind; url: string },
    tags: string[]
  ) => {
    const activeDialog = kb.dialog();
    setSubmitting(true);
    try {
      const result = await captureSource.mutateAsync({
        ...request,
        databaseId: kb.activeDatabaseId() ?? null,
        groupId: kb.activeGroupId() ?? null,
        tags,
      });
      toast.success(t('kb.listCaptureToast', { count: result.records.length }));
      const first = result.records[0];
      if (kb.dialog() === activeDialog) {
        if (first) kb.selectRecord(first.id);
        resetCapture();
      }
    } catch {
      toast.failure(t('kb.sourceCaptureError'));
    } finally {
      setSubmitting(false);
    }
  };

  const scenario = () =>
    captureScenario({
      telegram: capFormat() === 'telegram',
      url: capUrl(),
      content: capContent(),
    });

  /** What pressing Capture will do with what is typed so far. */
  const scenarioHint = () =>
    match(scenario().kind)
      .with('empty', () => t('kb.dialogCaptureHintEmpty'))
      .with('fetch', () => t('kb.dialogCaptureSourceUrlHint'))
      .with('invalidUrl', () => t('kb.sourceCaptureInvalidUrl'))
      .with('noteWithSource', () => t('kb.dialogCaptureHintNoteWithSource'))
      .with('note', () => t('kb.dialogCaptureHintNote'))
      .with('telegram', 'telegramEmpty', () =>
        t('kb.dialogCaptureHintTelegram')
      )
      .exhaustive();

  const canCapture = () =>
    match(scenario().kind)
      .with('empty', () => capTitle().trim().length > 0)
      .with('telegramEmpty', 'invalidUrl', () => false)
      .with('fetch', 'note', 'noteWithSource', 'telegram', () => true)
      .exhaustive();

  const submitCapture = async () => {
    if (submitting()) return;
    const activeDialog = kb.dialog();
    const format = capFormat();
    const body = capContent();
    const url = capUrl().trim();
    const tags = parseCommaList(capTags());
    const current = scenario();
    if (current.kind === 'telegramEmpty') return;
    if (current.kind === 'telegram') {
      await submitSourceCapture(
        { kind: 'telegram_export', payload: body },
        tags
      );
      return;
    }
    if (current.kind === 'invalidUrl') {
      toast.failure(t('kb.sourceCaptureInvalidUrl'));
      return;
    }
    if (current.kind === 'fetch') {
      await submitSourceCapture({ kind: current.source, url }, tags);
      return;
    }
    if (current.kind === 'empty' && !capTitle().trim()) return;
    // Handled above; this narrows `format` to a file type.
    if (format === 'telegram') return;
    setSubmitting(true);
    try {
      const created = await createRecord.mutateAsync({
        title: capTitle().trim() || undefined,
        fileType: format,
        databaseId: kb.activeDatabaseId() ?? null,
        groupId: kb.activeGroupId() ?? null,
        sourceUrl: capUrl().trim() || null,
        captureSource: capUrl().trim() ? 'web_clipper' : 'quick_capture',
        content: format === 'md' || format === 'txt' ? body : null,
        html: format === 'html' ? body : null,
        rawEml: format === 'eml' ? body : null,
        tags,
      });
      if (kb.dialog() === activeDialog) {
        kb.selectRecord(created.id);
        resetCapture();
      }
    } catch {
      toast.failure(t('kb.listCaptureError'));
    } finally {
      setSubmitting(false);
    }
  };

  const handleSmartGroupError = async (
    current: ReturnType<typeof kb.dialog>,
    error: unknown
  ) => {
    if (current.kind !== 'edit-smart-group') {
      toast.failure(t('kb.listCaptureError'));
      return;
    }
    const isConflict =
      thrownResultErrorHasCode(error, '409') ||
      (error instanceof Error &&
        /conflict|revision|modified concurrently/i.test(error.message));
    if (isConflict) {
      const refreshed = await kb.bootstrapQuery.refetch();
      const latest = refreshed.data?.smartGroups.find(
        (sg) => sg.id === current.smartGroup.id
      );
      if (latest && kb.dialog() === current) {
        kb.setDialog({ kind: 'edit-smart-group', smartGroup: latest });
      }
      toast.failure(t('kb.smartGroupConflictError'));
      return;
    }
    toast.failure(t('kb.saveError'));
  };

  const submitSmartGroup = async () => {
    const name = sgName().trim();
    if (!name || submitting()) return;
    const current = kb.dialog();
    setSubmitting(true);
    try {
      if (current.kind === 'edit-smart-group') {
        const existingPredicate = current.smartGroup.config.predicate;
        await updateSmartGroup.mutateAsync({
          id: current.smartGroup.id,
          body: {
            name,
            predicate: {
              databaseId: existingPredicate?.databaseId ?? null,
              groupId: existingPredicate?.groupId ?? null,
              tagOptionIds: existingPredicate?.tagOptionIds,
              query: sgQuery().trim() || null,
              tagNames: parseCommaList(sgTags()),
              fileTypes: parseCommaList(sgTypes()),
              inboxState: sgState() || null,
            },
            revision: current.smartGroup.revision,
          },
        });
        if (kb.dialog() === current) close();
        return;
      }
      const created = await createSmartGroup.mutateAsync({
        name,
        predicate: {
          query: sgQuery().trim() || null,
          tagNames: parseCommaList(sgTags()),
          fileTypes: parseCommaList(sgTypes()),
          inboxState: sgState() || null,
        },
        sort: 'rank',
        sortDirection: 'desc',
      });
      if (kb.dialog() === current) {
        kb.selectScope({ kind: 'smartGroup', smartGroupId: created.id });
        close();
      }
    } catch (error) {
      await handleSmartGroupError(current, error);
    } finally {
      setSubmitting(false);
    }
  };

  const isSmartRuleMutating = () =>
    createSmartRule.isPending ||
    updateSmartRule.isPending ||
    deleteSmartRule.isPending ||
    runSmartRule.isPending;

  return (
    <Dialog
      open={kb.dialog().kind !== 'closed'}
      onOpenChange={(open) => {
        if (!open) close();
      }}
      // The phone drawer sets its own width and scrolls its own body.
      class={isMobile() ? undefined : 'w-128'}
    >
      <div
        class={cn(
          'p-5',
          !isMobile() && 'max-h-[min(80dvh,48rem)] overflow-y-auto'
        )}
      >
        <Switch>
          <Match when={kb.dialog().kind === 'new-database'}>
            <form
              class="flex flex-col gap-3"
              onSubmit={(e) => {
                e.preventDefault();
                fireAndForget(submitCreateDatabase(), 'kb');
              }}
            >
              <Dialog.Title class="text-sm font-semibold text-ink">
                {t('kb.dialogCreateDatabaseTitle')}
              </Dialog.Title>
              <label class="text-xs text-ink-muted">
                {t('kb.dialogDatabaseNameLabel')}
                <Input
                  class="mt-1"
                  value={dbName()}
                  placeholder={t('kb.dialogDatabaseNamePlaceholder')}
                  data-testid="kb-dialog-db-name"
                  onInput={(e) => setDbName(e.currentTarget.value)}
                />
              </label>
              <label class="text-xs text-ink-muted">
                {t('kb.dialogDatabaseDescriptionLabel')}
                <Input
                  class="mt-1"
                  value={dbDesc()}
                  placeholder={t('kb.dialogDatabaseDescriptionPlaceholder')}
                  onInput={(e) => setDbDesc(e.currentTarget.value)}
                />
              </label>
              <div class="flex justify-end gap-2 pt-2">
                <Button type="button" variant="ghost" onClick={close}>
                  {t('kb.actionCancel')}
                </Button>
                <Button
                  type="submit"
                  disabled={submitting()}
                  data-testid="kb-dialog-db-submit"
                >
                  {t('kb.actionCreate')}
                </Button>
              </div>
            </form>
          </Match>

          <Match when={kb.dialog().kind === 'new-group'}>
            <form
              class="flex flex-col gap-3"
              onSubmit={(e) => {
                e.preventDefault();
                const current = kb.dialog();
                if (current.kind !== 'new-group') return;
                fireAndForget(
                  submitCreateGroup(current.databaseId, current.parentGroupId),
                  'kb'
                );
              }}
            >
              <Dialog.Title class="text-sm font-semibold text-ink">
                {(() => {
                  const current = kb.dialog();
                  return current.kind === 'new-group' && current.parentGroupId
                    ? t('kb.dialogCreateSubgroupTitle')
                    : t('kb.dialogCreateGroupTitle');
                })()}
              </Dialog.Title>
              <Show
                when={(() => {
                  const current = kb.dialog();
                  return current.kind === 'new-group'
                    ? current.parentGroupName
                    : undefined;
                })()}
              >
                {(parentName) => (
                  <p
                    class="text-xs text-ink-muted"
                    data-testid="kb-dialog-parent-group"
                  >
                    {t('kb.dialogParentGroupSelected', {
                      group: parentName(),
                    })}
                  </p>
                )}
              </Show>
              <label class="text-xs text-ink-muted">
                {t('kb.dialogGroupNameLabel')}
                <Input
                  class="mt-1"
                  value={groupName()}
                  placeholder={t('kb.dialogGroupNamePlaceholder')}
                  data-testid="kb-dialog-group-name"
                  onInput={(e) => setGroupName(e.currentTarget.value)}
                />
              </label>
              <div class="flex justify-end gap-2 pt-2">
                <Button type="button" variant="ghost" onClick={close}>
                  {t('kb.actionCancel')}
                </Button>
                <Button
                  type="submit"
                  disabled={submitting()}
                  data-testid="kb-dialog-group-submit"
                >
                  {t('kb.actionCreate')}
                </Button>
              </div>
            </form>
          </Match>

          <Match when={kb.dialog().kind === 'quick-capture'}>
            <form
              class="flex flex-col gap-3"
              onSubmit={(e) => {
                e.preventDefault();
                fireAndForget(submitCapture(), 'kb');
              }}
            >
              <Dialog.Title class="text-sm font-semibold text-ink">
                {t('kb.dialogCaptureTitle')}
              </Dialog.Title>
              <label class="text-xs text-ink-muted">
                {t('kb.dialogCaptureTitleLabel')}
                <Input
                  class="mt-1"
                  value={capTitle()}
                  disabled={capFormat() === 'telegram'}
                  placeholder={t('kb.dialogCaptureTitlePlaceholder')}
                  data-testid="kb-dialog-capture-title"
                  onInput={(e) => setCapTitle(e.currentTarget.value)}
                />
              </label>
              <div
                role="group"
                aria-labelledby={captureFormatLabelId}
                class="flex flex-wrap items-center gap-1.5"
              >
                <span
                  id={captureFormatLabelId}
                  class="w-full text-xs text-ink-muted"
                >
                  {t('kb.dialogCaptureFileTypeLabel')}
                </span>
                <For each={['md', 'html', 'eml', 'txt'] as const}>
                  {(fmt) => (
                    <Button
                      type="button"
                      size="xs"
                      variant={capFormat() === fmt ? 'primary' : 'secondary'}
                      aria-pressed={capFormat() === fmt}
                      onClick={() => setCapFormat(fmt)}
                    >
                      {fmt.toUpperCase()}
                    </Button>
                  )}
                </For>
                <Button
                  type="button"
                  size="xs"
                  variant={capFormat() === 'telegram' ? 'primary' : 'secondary'}
                  aria-pressed={capFormat() === 'telegram'}
                  data-testid="kb-dialog-capture-format-telegram"
                  onClick={() => setCapFormat('telegram')}
                >
                  {t('kb.dialogCaptureTelegramExport')}
                </Button>
              </div>
              <label class="text-xs text-ink-muted">
                {t('kb.dialogCaptureSourceUrlLabel')}
                <Input
                  class="mt-1"
                  value={capUrl()}
                  disabled={capFormat() === 'telegram'}
                  inputmode="url"
                  placeholder={t('kb.dialogCaptureSourceUrlPlaceholder')}
                  data-testid="kb-dialog-capture-url"
                  onInput={(e) => setCapUrl(e.currentTarget.value)}
                />
              </label>
              <label class="text-xs text-ink-muted">
                {t('kb.dialogCaptureContentLabel')}
                <textarea
                  rows={5}
                  value={capContent()}
                  placeholder={t('kb.dialogCaptureContentPlaceholder')}
                  data-testid="kb-dialog-capture-content"
                  onInput={(e) => setCapContent(e.currentTarget.value)}
                  class="mt-1 block w-full rounded-md border border-edge bg-surface px-2.5 py-2 text-xs text-ink outline-none focus:ring-2 focus:ring-accent"
                />
              </label>
              <p
                role="status"
                data-testid="kb-dialog-capture-hint"
                class={cn(
                  'rounded-md bg-hover px-2.5 py-2 text-xs',
                  scenario().kind === 'invalidUrl'
                    ? 'text-failure-ink'
                    : 'text-ink-muted'
                )}
              >
                {scenarioHint()}
              </p>
              <label class="text-xs text-ink-muted">
                {t('kb.dialogCaptureTagsLabel')}
                <Input
                  class="mt-1"
                  value={capTags()}
                  placeholder={t('kb.dialogCaptureTagsPlaceholder')}
                  onInput={(e) => setCapTags(e.currentTarget.value)}
                />
              </label>
              <div class="flex justify-end gap-2 pt-2">
                <Button type="button" variant="ghost" onClick={close}>
                  {t('kb.actionCancel')}
                </Button>
                <Button
                  type="submit"
                  disabled={submitting() || !canCapture()}
                  data-testid="kb-dialog-capture-submit"
                >
                  {t('kb.actionCapture')}
                </Button>
              </div>
            </form>
          </Match>

          <Match
            when={
              kb.dialog().kind === 'new-smart-group' ||
              kb.dialog().kind === 'edit-smart-group'
            }
          >
            <form
              class="flex flex-col gap-3"
              onSubmit={(e) => {
                e.preventDefault();
                fireAndForget(submitSmartGroup(), 'kb');
              }}
            >
              <Dialog.Title class="text-sm font-semibold text-ink">
                {kb.dialog().kind === 'edit-smart-group'
                  ? t('kb.dialogSmartGroupEditTitle')
                  : t('kb.dialogSmartGroupCreateTitle')}
              </Dialog.Title>
              <label class="text-xs text-ink-muted">
                {t('kb.dialogSmartGroupNameLabel')}
                <Input
                  class="mt-1"
                  value={sgName()}
                  placeholder={t('kb.dialogSmartGroupNamePlaceholder')}
                  data-testid="kb-dialog-sg-name"
                  onInput={(e) => setSgName(e.currentTarget.value)}
                />
              </label>
              <label class="text-xs text-ink-muted">
                {t('kb.dialogSmartGroupQueryLabel')}
                <Input
                  class="mt-1"
                  value={sgQuery()}
                  placeholder={t('kb.dialogSmartGroupQueryPlaceholder')}
                  data-testid="kb-dialog-sg-query"
                  onInput={(e) => setSgQuery(e.currentTarget.value)}
                />
              </label>
              <label class="text-xs text-ink-muted">
                {t('kb.dialogSmartGroupTagsLabel')}
                <Input
                  class="mt-1"
                  value={sgTags()}
                  placeholder={t('kb.dialogSmartGroupTagsPlaceholder')}
                  data-testid="kb-dialog-sg-tags"
                  onInput={(e) => setSgTags(e.currentTarget.value)}
                />
              </label>
              <label class="text-xs text-ink-muted">
                {t('kb.dialogSmartGroupFileTypesLabel')}
                <Input
                  class="mt-1"
                  value={sgTypes()}
                  placeholder={t('kb.dialogSmartGroupFileTypesPlaceholder')}
                  data-testid="kb-dialog-sg-types"
                  onInput={(e) => setSgTypes(e.currentTarget.value)}
                />
              </label>
              <div class="flex flex-wrap gap-1.5">
                <For
                  each={
                    [
                      ['', t('kb.dialogAnyState')],
                      ['inbox', t('kb.dialogStateInbox')],
                      ['filed', t('kb.dialogStateFiled')],
                      ['archived', t('kb.dialogStateArchived')],
                    ] as const
                  }
                >
                  {([value, label]) => (
                    <Button
                      type="button"
                      size="xs"
                      variant={sgState() === value ? 'primary' : 'secondary'}
                      onClick={() => setSgState(value)}
                    >
                      {label}
                    </Button>
                  )}
                </For>
              </div>
              <div class="flex justify-end gap-2 pt-2">
                <Button type="button" variant="ghost" onClick={close}>
                  {t('kb.actionCancel')}
                </Button>
                <Button
                  type="submit"
                  disabled={submitting()}
                  data-testid="kb-dialog-sg-submit"
                >
                  {t('kb.actionSave')}
                </Button>
              </div>
            </form>
          </Match>

          <Match when={kb.dialog().kind === 'smart-rules'}>
            {(() => {
              const current = () => {
                const state = kb.dialog();
                return state.kind === 'smart-rules' ? state : undefined;
              };
              const databaseName = () => {
                const dbId = current()?.databaseId;
                if (!dbId) return undefined;
                return kb.bootstrapQuery.data?.databases.find(
                  (db) => db.id === dbId
                )?.name;
              };

              return (
                <Show when={current()}>
                  {(state) => (
                    <KbSmartRulesManager
                      databaseId={state().databaseId}
                      databaseName={databaseName()}
                      rules={smartRulesQuery.data ?? []}
                      groups={kb.bootstrapQuery.data?.groups ?? []}
                      routines={ownedRoutines()}
                      isLoading={
                        smartRulesQuery.isPending && !smartRulesQuery.data
                      }
                      isMutating={isSmartRuleMutating()}
                      onClose={close}
                      onCreateRule={async (draft) => {
                        try {
                          await createSmartRule.mutateAsync({
                            databaseId: draft.databaseId,
                            name: draft.name,
                            enabled: draft.enabled,
                            triggerKind: draft.triggerKind,
                            scheduleIntervalMinutes:
                              draft.scheduleIntervalMinutes,
                            filterQuery: draft.filterQuery,
                            actions: draft.actions,
                          });
                        } catch {
                          toast.failure(t('kb.saveError'));
                        }
                      }}
                      onToggleRule={async (ruleId, enabled) => {
                        try {
                          await updateSmartRule.mutateAsync({
                            id: ruleId,
                            body: { enabled },
                          });
                        } catch {
                          toast.failure(t('kb.saveError'));
                        }
                      }}
                      onRunRule={async (ruleId) => {
                        try {
                          const result = await runSmartRule.mutateAsync(ruleId);
                          toast.success(
                            t('kb.smartRuleRunToast', {
                              count: result.matchedCount,
                              matched: result.matchedCount,
                              modified: result.modifiedRecordIds.length,
                            })
                          );
                          const failedRoutines =
                            result.failedRoutineIds?.length ?? 0;
                          if (failedRoutines > 0) {
                            toast.failure(
                              t('kb.smartRuleRoutineFailedToast', {
                                count: failedRoutines,
                              })
                            );
                          }
                        } catch {
                          toast.failure(t('kb.saveError'));
                        }
                      }}
                      onDeleteRule={async (ruleId) => {
                        try {
                          await deleteSmartRule.mutateAsync(ruleId);
                        } catch {
                          toast.failure(t('kb.saveError'));
                        }
                      }}
                    />
                  )}
                </Show>
              );
            })()}
          </Match>
        </Switch>
      </div>
    </Dialog>
  );
}
