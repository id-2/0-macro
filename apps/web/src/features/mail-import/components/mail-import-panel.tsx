import { formatLocale, t } from '@app/lib/i18n';
import { humanFileSize } from '@core/util/humanFileSize';
import { Button, ConfirmDialog, ProgressPill, Skeleton } from '@ui';
import { createSignal, For, Match, Show, Switch } from 'solid-js';
import { match } from 'ts-pattern';
import { VList } from 'virtua/solid';
import { SettingsSelect } from '../../settings/components/settings-select';
import {
  SettingsCard,
  SettingsRow,
  SettingsSection,
} from '../../settings/primitives';
import type { MailImportDisplay, MailImportInbox } from '../context/contracts';
import {
  canRollBackMailImport,
  type MailImportFailure,
  type MailImportItem,
  type MailImportJob,
  type MailImportRollback,
  mailImportCatchUpOrigin,
  mailImportProgress,
} from '../core/mail-import';
import { MailSourceStep } from './mail-source-step';

function failureText(failure: MailImportFailure): string {
  return match(failure)
    .with('no-files', () => t('mailImport.noFiles'))
    .with('invalid-files', () => t('mailImport.invalidFiles'))
    .with('too-many-files', () => t('mailImport.tooManyFiles'))
    .with('file-too-large', () => t('mailImport.fileTooLarge'))
    .with('archive-too-large', () => t('mailImport.archiveTooLarge'))
    .with('read-failed', () => t('mailImport.readFailed'))
    .with('request-failed', () => t('mailImport.requestFailed'))
    .with('files-missing', () => t('mailImport.filesMissing'))
    .exhaustive();
}

function stateLabel(job: MailImportJob): string {
  return match(job.state)
    .with('planned', () => t('mailImport.planned'))
    .with('running', () => t('mailImport.running'))
    .with('paused', () => t('mailImport.paused'))
    .with('completed', () => t('mailImport.completed'))
    .with('cancelled', () => t('mailImport.cancelled'))
    .with('unavailable', () => t('mailImport.unavailable'))
    .exhaustive();
}

function itemLabel(item: MailImportItem): string {
  if (item.rollback === 'removed') return t('mailImport.itemRolledBack');
  if (item.deleted) return t('mailImport.itemDeleted');
  if (item.rollback === 'kept') return t('mailImport.itemKept');
  return match(item.state)
    .with('pending', () => t('mailImport.itemPending'))
    .with('imported', () =>
      item.alreadyPresent
        ? t('mailImport.itemAlreadyPresent')
        : t('mailImport.itemImported')
    )
    .with('failed', () => t('mailImport.itemFailed'))
    .with('unavailable', () => t('mailImport.unavailable'))
    .exhaustive();
}

function RollbackSummary(props: { rollback: MailImportRollback }) {
  return (
    <div class="flex flex-col gap-2">
      <p>
        {t('mailImport.rollbackRemovable', {
          count: props.rollback.removable,
        })}
      </p>
      <Show when={props.rollback.alreadyPresent > 0}>
        <p>
          {t('mailImport.rollbackAlreadyPresent', {
            count: props.rollback.alreadyPresent,
          })}
        </p>
      </Show>
      <Show when={props.rollback.kept.length > 0}>
        <p>
          {t('mailImport.rollbackKept', { count: props.rollback.kept.length })}
        </p>
        <ul class="ph-no-capture max-h-32 overflow-y-auto break-all text-xs">
          <For each={props.rollback.kept}>
            {(message) => <li>{message.filename}</li>}
          </For>
        </ul>
      </Show>
    </div>
  );
}

function importDate(value: string): string {
  return new Intl.DateTimeFormat(formatLocale(), {
    dateStyle: 'medium',
    timeStyle: 'short',
  }).format(new Date(value));
}

function ImportItems(props: {
  job: MailImportJob;
  onOpenThread: (id: string) => void;
}) {
  return (
    <div class="h-64 min-w-0" role="region" aria-label={t('mailImport.files')}>
      <VList data={props.job.items} style={{ height: '100%' }}>
        {(item) => (
          <div class="flex min-h-14 min-w-0 flex-wrap items-center justify-between gap-2 border-b border-edge-muted px-4 py-2">
            <div class="min-w-0 flex-1 basis-40">
              <p class="ph-no-capture break-all text-sm">{item.filename}</p>
              <p class="text-xs text-ink-muted">{itemLabel(item)}</p>
            </div>
            <Show
              when={item.state === 'imported' && !item.deleted && item.threadId}
            >
              {(id) => (
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => props.onOpenThread(id())}
                >
                  {t('mailImport.openMessage')}
                </Button>
              )}
            </Show>
          </div>
        )}
      </VList>
    </div>
  );
}

export function MailImportPanel(props: {
  display: MailImportDisplay;
  inboxes: readonly MailImportInbox[];
  inboxStatus: 'loading' | 'failed' | 'ready';
  onRefreshInboxes: () => void;
  jobs: readonly MailImportJob[];
  historyLoading: boolean;
  historyFailed: boolean;
  historyFetching: boolean;
  historyPaused: boolean;
  historyHasMore: boolean;
  historyLoadingMore: boolean;
  historyLoadMoreFailed: boolean;
  onSelectFiles: (files: readonly File[], targetLinkId: string) => void;
  onConfirm: () => void;
  onPause: () => void;
  onCancel: () => void;
  onReset: () => void;
  onRetryPlan: () => void;
  onOpenJob: (id: string) => void;
  onPreviewRollback: () => void;
  onDismissRollback: () => void;
  onConfirmRollback: () => void;
  onRefreshHistory: () => void;
  onLoadMoreHistory: () => void;
  onOpenThread: (id: string) => void;
}) {
  const [target, setTarget] = createSignal('');
  const [catchingUp, setCatchingUp] = createSignal<string>();
  let fileInput: HTMLInputElement | undefined;
  const selectedTarget = () =>
    props.inboxes.find((inbox) => inbox.id === target())?.id ??
    props.inboxes[0]?.id ??
    '';
  const jobDisplay = () =>
    props.display.kind === 'job' ? props.display : undefined;
  const retryTarget = () =>
    props.display.kind === 'failed'
      ? props.display.planTargetLinkId
      : undefined;
  const busy = () =>
    !['idle', 'failed', 'job'].includes(props.display.kind) ||
    !!jobDisplay()?.busy;
  const chooseFiles = () => fileInput?.click();

  return (
    <SettingsSection
      title={t('mailImport.title')}
      target="Import mail"
      description={t('mailImport.description')}
    >
      <input
        ref={fileInput}
        type="file"
        class="sr-only"
        tabIndex={-1}
        aria-label={t('mailImport.chooseFiles')}
        accept=".eml,message/rfc822"
        multiple
        onChange={(event) => {
          const files = Array.from(event.currentTarget.files ?? []);
          event.currentTarget.value = '';
          if (files.length > 0)
            props.onSelectFiles(
              files,
              jobDisplay()?.job.targetLinkId ?? selectedTarget()
            );
        }}
      />
      <SettingsCard>
        <Show when={props.inboxStatus === 'loading'}>
          <div class="p-4">
            <Skeleton.Root label={t('mailImport.loadingInboxes')}>
              <Skeleton.Line size="base" width="3/4" />
            </Skeleton.Root>
          </div>
        </Show>
        <Show when={props.inboxStatus === 'failed'}>
          <SettingsRow
            stackOnNarrow
            label={<span role="alert">{t('mailImport.inboxesFailed')}</span>}
          >
            <Button
              variant="secondary"
              size="sm"
              onClick={props.onRefreshInboxes}
            >
              {t('mailImport.retryInboxes')}
            </Button>
          </SettingsRow>
        </Show>
        <Show when={props.inboxStatus === 'ready'}>
          <Show
            when={props.inboxes.length > 0}
            fallback={
              <SettingsRow
                label={t('mailImport.noInbox')}
                description={t('mailImport.noInboxDescription')}
              />
            }
          >
            <Show
              when={
                props.display.kind === 'idle' ||
                (props.display.kind === 'failed' && !retryTarget())
              }
            >
              <SettingsRow
                stackOnNarrow
                label={t('mailImport.destination')}
                description={t('mailImport.inboxAccess')}
              >
                <div class="ph-no-capture min-w-0 w-full @[460px]:w-64">
                  <SettingsSelect
                    label={t('mailImport.destination')}
                    options={props.inboxes.map((inbox) => ({
                      id: inbox.id,
                      name: inbox.address,
                    }))}
                    value={selectedTarget()}
                    onChange={setTarget}
                  />
                </div>
              </SettingsRow>
              <SettingsRow
                stackOnNarrow
                label={t('mailImport.archiveFiles')}
                description={t('mailImport.limits')}
              >
                <Button size="sm" onClick={chooseFiles}>
                  {t('mailImport.chooseFiles')}
                </Button>
              </SettingsRow>
              <MailSourceStep targetLinkId={selectedTarget()} />
            </Show>
          </Show>
        </Show>
        <Switch>
          <Match when={props.display.kind === 'hashing' && props.display}>
            {(state) => (
              <SettingsRow
                stackOnNarrow
                label={t('mailImport.checkingFiles')}
                description={t('mailImport.localCheck')}
              >
                <ProgressPill
                  value={state().done}
                  max={state().total}
                  label={t('mailImport.checkedCount', {
                    count: state().done,
                    total: state().total,
                  })}
                />
              </SettingsRow>
            )}
          </Match>
          <Match
            when={
              props.display.kind === 'planning' ||
              props.display.kind === 'loading'
            }
          >
            <div class="p-4">
              <Skeleton.Root label={t('mailImport.loadingPlan')}>
                <Skeleton.Line size="base" width="3/4" />
                <Skeleton.Line size="sm" width="1/2" />
              </Skeleton.Root>
            </div>
          </Match>
          <Match when={props.display.kind === 'failed' && props.display}>
            {(state) => (
              <SettingsRow
                stackOnNarrow
                label={<span role="alert">{failureText(state().failure)}</span>}
                description={
                  retryTarget()
                    ? (props.inboxes.find((inbox) => inbox.id === retryTarget())
                        ?.address ?? t('mailImport.destinationUnavailable'))
                    : undefined
                }
              >
                <Show when={retryTarget()}>
                  <div class="flex flex-wrap gap-2">
                    <Button
                      variant="secondary"
                      size="sm"
                      disabled={
                        !props.inboxes.some(
                          (inbox) => inbox.id === retryTarget()
                        )
                      }
                      onClick={props.onRetryPlan}
                    >
                      {t('mailImport.retryPlan')}
                    </Button>
                    <Button variant="ghost" size="sm" onClick={props.onReset}>
                      {t('mailImport.closeDetails')}
                    </Button>
                  </div>
                </Show>
              </SettingsRow>
            )}
          </Match>
          <Match when={jobDisplay()}>
            {(state) => {
              const job = () => state().job;
              const progress = () => mailImportProgress(job());
              const resumable = () =>
                ['planned', 'running', 'paused'].includes(job().state);
              const targetAvailable = () =>
                props.inboxes.some((inbox) => inbox.id === job().targetLinkId);
              const catchUpOrigin = () =>
                targetAvailable() ? mailImportCatchUpOrigin(job()) : undefined;
              return (
                <>
                  <SettingsRow
                    stackOnNarrow
                    label={stateLabel(job())}
                    description={
                      props.inboxes.find(
                        (inbox) => inbox.id === job().targetLinkId
                      )?.address ?? t('mailImport.destinationUnavailable')
                    }
                  >
                    <ProgressPill
                      value={progress().imported + progress().failed}
                      max={progress().total}
                      label={t('mailImport.progress', {
                        count: progress().imported + progress().failed,
                        total: progress().total,
                      })}
                    />
                  </SettingsRow>
                  <div
                    class="flex flex-col gap-2 px-4 py-3 text-sm text-ink-muted"
                    role="status"
                    aria-live="polite"
                  >
                    <p>
                      {t('mailImport.resultCounts', {
                        imported: progress().imported,
                        failed: progress().failed,
                        pending: progress().pending,
                      })}
                    </p>
                    <Show when={progress().alreadyPresent > 0}>
                      <p>
                        {t('mailImport.alreadyPresent', {
                          count: progress().alreadyPresent,
                        })}
                      </p>
                    </Show>
                    <Show when={progress().removed + progress().kept > 0}>
                      <p>
                        {t('mailImport.rollbackResult', {
                          removed: progress().removed,
                          kept: progress().kept,
                        })}
                      </p>
                    </Show>
                    <Show when={job().state === 'planned'}>
                      <p>
                        {t('mailImport.planDetails', {
                          count: progress().total,
                          bytes: humanFileSize(progress().bytes, false),
                        })}
                      </p>
                      <p>{t('mailImport.inboxAccess')}</p>
                      <p>
                        {t('mailImport.fallbackDate', {
                          date: importDate(job().fallbackReceivedAt),
                        })}
                      </p>
                    </Show>
                    <Show when={resumable()}>
                      <p>{t('mailImport.keepTabOpen')}</p>
                      <p>
                        {t('mailImport.matchedFiles', {
                          count: state().available,
                          pending: progress().pending,
                        })}
                      </p>
                    </Show>
                    <Show
                      when={
                        job().state === 'completed' && progress().failed > 0
                      }
                    >
                      <p>{t('mailImport.failedFilesRemain')}</p>
                    </Show>
                    <Show when={state().failure}>
                      {(failure) => (
                        <p role="alert" class="text-failure">
                          {failureText(failure())}
                        </p>
                      )}
                    </Show>
                  </div>
                  <ImportItems job={job()} onOpenThread={props.onOpenThread} />
                  <div class="flex flex-wrap items-center gap-2 p-4">
                    <Show when={resumable() && !state().busy}>
                      <Button
                        variant="secondary"
                        size="sm"
                        disabled={!targetAvailable()}
                        onClick={chooseFiles}
                      >
                        {t('mailImport.reselectFiles')}
                      </Button>
                      <Button
                        size="sm"
                        disabled={!targetAvailable() || state().available === 0}
                        onClick={props.onConfirm}
                      >
                        {job().state === 'planned'
                          ? t('mailImport.confirm', {
                              count: state().available,
                            })
                          : t('mailImport.continue', {
                              count: state().available,
                            })}
                      </Button>
                    </Show>
                    <Show when={job().state === 'running'}>
                      <Button
                        variant="ghost"
                        size="sm"
                        disabled={state().busy === 'controlling'}
                        onClick={props.onPause}
                      >
                        {t('mailImport.pause')}
                      </Button>
                    </Show>
                    <Show when={resumable()}>
                      <Button
                        variant="ghost"
                        size="sm"
                        disabled={state().busy === 'controlling'}
                        onClick={props.onCancel}
                      >
                        {t('mailImport.cancel')}
                      </Button>
                    </Show>
                    <Show when={!state().busy && catchUpOrigin()}>
                      <Button
                        variant="secondary"
                        size="sm"
                        aria-expanded={catchingUp() === job().id}
                        onClick={() =>
                          setCatchingUp((id) =>
                            id === job().id ? undefined : job().id
                          )
                        }
                      >
                        {t('mailImport.catchUp')}
                      </Button>
                    </Show>
                    <Show
                      when={
                        targetAvailable() &&
                        (state().busy === 'rolling-back' ||
                          (!state().busy && canRollBackMailImport(job())))
                      }
                    >
                      <Button
                        variant="ghost"
                        size="sm"
                        disabled={!!state().busy}
                        onClick={props.onPreviewRollback}
                      >
                        {t('mailImport.rollBack')}
                      </Button>
                    </Show>
                    <Show when={!state().busy}>
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => props.onOpenJob(job().id)}
                      >
                        {t('mailImport.refresh')}
                      </Button>
                      <Button variant="ghost" size="sm" onClick={props.onReset}>
                        {t('mailImport.closeDetails')}
                      </Button>
                    </Show>
                  </div>
                  <Show when={catchingUp() === job().id && catchUpOrigin()}>
                    {(origin) => (
                      <MailSourceStep
                        targetLinkId={job().targetLinkId}
                        catchUp={origin()}
                      />
                    )}
                  </Show>
                  <ConfirmDialog
                    open={!!state().rollback}
                    onOpenChange={(open) => !open && props.onDismissRollback()}
                    title={t('mailImport.rollbackTitle')}
                    body={
                      <Show when={state().rollback}>
                        {(rollback) => (
                          <RollbackSummary rollback={rollback()} />
                        )}
                      </Show>
                    }
                    confirmLabel={t('mailImport.rollbackConfirm', {
                      count: state().rollback?.removable ?? 0,
                    })}
                    cancelLabel={t('mailImport.rollbackDismiss')}
                    tone="danger"
                    pending={state().busy === 'rolling-back'}
                    onConfirm={props.onConfirmRollback}
                  />
                </>
              );
            }}
          </Match>
        </Switch>
      </SettingsCard>
      <SettingsCard>
        <SettingsRow stackOnNarrow label={t('mailImport.history')}>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy() || props.historyFetching || props.historyPaused}
            onClick={props.onRefreshHistory}
          >
            {t('mailImport.refresh')}
          </Button>
        </SettingsRow>
        <Show when={props.historyLoading && !props.historyPaused}>
          <div class="p-4">
            <Skeleton.Root label={t('mailImport.loadingHistory')}>
              <Skeleton.Line size="base" width="3/5" />
            </Skeleton.Root>
          </div>
        </Show>
        <Show when={props.historyPaused}>
          <p role="status" class="px-4 py-3 text-sm text-ink-muted">
            {t('mailImport.historyPaused')}
          </p>
        </Show>
        <Show when={props.historyFailed}>
          <p role="alert" class="px-4 py-3 text-sm text-failure">
            {t('mailImport.historyFailed')}
          </p>
        </Show>
        <Show
          when={
            !props.historyLoading &&
            !props.historyFailed &&
            !props.historyHasMore &&
            props.jobs.length === 0
          }
        >
          <p class="px-4 py-3 text-sm text-ink-muted">
            {t('mailImport.noHistory')}
          </p>
        </Show>
        <For each={props.jobs}>
          {(job) => (
            <SettingsRow
              stackOnNarrow
              label={t('mailImport.historyEntry', {
                count: job.items.length,
                date: importDate(job.createdAt),
              })}
              description={stateLabel(job)}
            >
              <Button
                variant="ghost"
                size="sm"
                disabled={busy()}
                onClick={() => props.onOpenJob(job.id)}
              >
                {t('mailImport.viewImport')}
              </Button>
            </SettingsRow>
          )}
        </For>
        <Show when={props.historyLoadMoreFailed}>
          <p role="alert" class="px-4 py-3 text-sm text-failure">
            {t('mailImport.olderHistoryFailed')}
          </p>
        </Show>
        <Show when={props.historyHasMore}>
          <div class="px-4 py-3">
            <Button
              variant="ghost"
              size="sm"
              disabled={busy() || props.historyFetching || props.historyPaused}
              onClick={props.onLoadMoreHistory}
            >
              <Switch fallback={t('mailImport.loadOlder')}>
                <Match when={props.historyLoadingMore}>
                  {t('mailImport.loadingOlder')}
                </Match>
                <Match when={props.historyLoadMoreFailed}>
                  {t('mailImport.retryOlder')}
                </Match>
              </Switch>
            </Button>
          </div>
        </Show>
      </SettingsCard>
    </SettingsSection>
  );
}
