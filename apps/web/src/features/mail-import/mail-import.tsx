import { TraceFlow, useFlow, usePending } from '@app/observability/flow';
import {
  startUiOperation,
  type UiOperation,
} from '@app/observability/ui-operation';
import { useSettingsState } from '@core/constant/SettingsState';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  isCurrentQueryAccount,
  type QueryAccount,
} from '@queries/auth/account-scope';
import { useQueryAccount } from '@queries/auth/use-query-account';
import { useEmailLinksQuery } from '@queries/email/link';
import { queryReadyGate } from '@queries/gate';
import type { Span } from '@rox-one/observability';
import { useNavigate } from '@solidjs/router';
import { createEffect, onCleanup, Show } from 'solid-js';
import { MailImportPanel } from './components/mail-import-panel';
import type { MailImportTrace } from './context/contracts';
import { mailImportProgress } from './core/mail-import';
import {
  createMailImportSource,
  useMailImportHistory,
} from './mail-import-adapter';
import { createMailImportFlow } from './primitives/import-flow';

function MailImportForAccount(props: { account: QueryAccount }) {
  const account = props.account;
  const viewFlow = useFlow();
  let operation: UiOperation | undefined;
  const trace: MailImportTrace = (phase, work) => {
    const parent = operation;
    parent?.span.setAttr('email.import.job_id', phase.jobId);
    const run = async (span: Span) => {
      span.setAttr('email.import.job_id', phase.jobId);
      span.setAttr('email.import.outcome', 'success');
      if (phase.bytes !== undefined)
        span.setAttr('email.import.bytes', phase.bytes);
      if (phase.count !== undefined)
        span.setAttr('email.import.count', phase.count);
      if (phase.action) span.setAttr('email.import.action', phase.action);
      return work({
        run: (next) => span.run(next),
        failed: (failure) => {
          span.setAttr('email.import.outcome', 'error');
          span.error(failure);
        },
        cancelled: () => span.setAttr('email.import.outcome', 'cancelled'),
      });
    };
    return parent
      ? parent.span.span(`email.import.${phase.name}`, run)
      : viewFlow.task(`email.import.${phase.name}`, run);
  };
  const links = useEmailLinksQuery();
  const history = useMailImportHistory(account);
  const source = createMailImportSource(account);
  const flow = createMailImportFlow(
    source,
    () => isCurrentQueryAccount(account),
    trace
  );
  usePending('email.import.inboxes', () => links.isLoading);
  usePending('email.import.history', history.loading);
  createEffect(() => {
    const state = flow.state();
    if (!operation || !['idle', 'failed', 'job'].includes(state.t)) return;
    if (state.t === 'job') {
      const progress = mailImportProgress(state.job);
      operation.span.setAttr('email.import.state', state.job.state);
      operation.span.setAttr('email.import.imported', progress.imported);
      operation.span.setAttr('email.import.failed', progress.failed);
      operation.span.setAttr('email.import.pending', progress.pending);
      operation.span.setAttr('email.import.removed', progress.removed);
      operation.span.setAttr('email.import.kept', progress.kept);
    }
    if (state.t === 'failed' || (state.t === 'job' && state.failure)) {
      operation.finish('error');
    } else {
      operation.afterPaint();
    }
    operation = undefined;
  });
  onCleanup(() => operation?.cancel());
  function act(
    action:
      | 'prepare'
      | 'confirm'
      | 'pause'
      | 'cancel'
      | 'reset'
      | 'retry_plan'
      | 'open'
      | 'preview_rollback'
      | 'rollback',
    work: () => void
  ) {
    operation?.cancel();
    // The existing panel stays mounted: this is a measured submit, not navigation.
    operation = startUiOperation(`email.import.${action}`);
    operation.run(work);
  }
  const navigate = useNavigate();
  const { closeSettings } = useSettingsState();
  const inboxes = () =>
    queryReadyGate(links)
      ? links.data.links
          .filter(
            (link) =>
              link.provider === 'ROX' &&
              link.rox_id === account.userId &&
              !link.removing
          )
          .map((link) => ({ id: link.id, address: link.email_address }))
      : [];

  const inboxStatus = () => {
    if (queryReadyGate(links)) return 'ready';
    if (links.isError) return 'failed';
    return 'loading';
  };

  return (
    <MailImportPanel
      display={flow.display()}
      inboxes={inboxes()}
      inboxStatus={inboxStatus()}
      onRefreshInboxes={() => fireAndForget(links.refetch(), 'mail-import')}
      jobs={history.jobs()}
      historyLoading={history.loading()}
      historyFailed={history.failed()}
      historyFetching={history.fetching()}
      historyPaused={history.paused()}
      historyHasMore={history.hasMore()}
      historyLoadingMore={history.loadingMore()}
      historyLoadMoreFailed={history.loadMoreFailed()}
      onSelectFiles={(files, target) =>
        act('prepare', () => flow.select(files, target))
      }
      onConfirm={() => act('confirm', () => flow.dispatch({ t: 'confirm' }))}
      onPause={() =>
        act('pause', () => flow.dispatch({ t: 'control', action: 'pause' }))
      }
      onCancel={() =>
        act('cancel', () => flow.dispatch({ t: 'control', action: 'cancel' }))
      }
      onReset={() => act('reset', () => flow.dispatch({ t: 'reset' }))}
      onRetryPlan={() =>
        act('retry_plan', () => flow.dispatch({ t: 'retry-plan' }))
      }
      onOpenJob={(id) => act('open', () => flow.dispatch({ t: 'open', id }))}
      onPreviewRollback={() =>
        act('preview_rollback', () => flow.dispatch({ t: 'preview-rollback' }))
      }
      onDismissRollback={() => flow.dispatch({ t: 'dismiss-rollback' })}
      onConfirmRollback={() =>
        act('rollback', () => flow.dispatch({ t: 'confirm-rollback' }))
      }
      onRefreshHistory={history.refresh}
      onLoadMoreHistory={history.loadMore}
      onOpenThread={(id) => {
        closeSettings();
        navigate(`/app/mail/${encodeURIComponent(id)}`);
      }}
    />
  );
}

/** A login change disposes file handles and cancels the previous account's work. */
export function MailImportSettings() {
  const account = useQueryAccount();
  return (
    <Show when={account()} keyed>
      {(current) => (
        <TraceFlow name="email.import">
          <MailImportForAccount account={current} />
        </TraceFlow>
      )}
    </Show>
  );
}
