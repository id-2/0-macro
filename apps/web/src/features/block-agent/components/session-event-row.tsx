import { formatLocale, t } from '@app/lib/i18n';
import { formatCompactRelativeTimestamp } from '@entity/utils/timestamp';
import CheckCircle from '@icon/system/regular/check-circle.svg';
import ClipboardText from '@icon/system/regular/clipboard-text.svg';
import DownloadSimple from '@icon/system/regular/download-simple.svg';
import Info from '@icon/system/regular/info.svg';
import Plug from '@icon/system/regular/plug.svg';
import type {
  ImportPlan,
  ImportSettlement,
  ImportWorkspace,
  ReviewOutcome,
  SessionNotification,
} from '@service-agent-fold/generated/types';
import { Button } from '@ui/components/Button';
import { TruncatedText } from '@ui/components/Tooltip';
import { Show } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { match } from 'ts-pattern';

function reviewSummary(
  payload: ReviewOutcome,
  settled: boolean,
  viewerId?: string
) {
  const total = payload.items.length;
  const failed = payload.items.filter((item) => !!item.error).length;
  const uncertain = payload.items.filter(
    (item) => item.status === 'unknown' && !item.error
  ).length;
  const completed = payload.items.filter(
    (item) => item.status === 'completed'
  ).length;
  const approved = payload.items.filter(
    (item) => item.status === 'completed' || item.status === 'submitting'
  ).length;
  const count = t('agentSession.items', { count: total });
  const own = payload.by === viewerId;
  let summary: string;
  if (payload.outcome === 'dismissed') {
    summary = own
      ? t('agentSession.youDismissed', { items: count })
      : t('agentSession.ownerDismissed', { items: count });
  } else if (payload.outcome === 'refused') {
    // Nothing started; the review is open again, unchanged.
    return { summary: t('agentSession.reviewNotStarted'), failed: true };
  } else if (settled) {
    summary = t('agentSession.reviewFinished', { completed, items: count });
  } else {
    const items =
      payload.outcome === 'approved'
        ? count
        : t('agentSession.someOf', { some: approved, items: count });
    summary = own
      ? t('agentSession.youApproved', { items })
      : t('agentSession.ownerApproved', { items });
  }
  const parts = [summary];
  if (failed) parts.push(t('agentSession.failedCount', { count: failed }));
  if (uncertain)
    parts.push(t('agentSession.unconfirmedCount', { count: uncertain }));
  return { summary: parts.join(' · '), failed: failed > 0 || uncertain > 0 };
}

/** Events stored before Linear and Jira imports carry no source: Notion's. */
function importLabel(source: ImportWorkspace = 'notion') {
  const from = (app: string) => t('agentSession.importFrom', { app });
  return match(source)
    .with('notion', () => t('agentSession.import'))
    .with('linear', () => from('Linear'))
    .with('jira', () => from('Jira'))
    .with('asana', () => from('Asana'))
    .with('hubspot', () => from('HubSpot'))
    .with('attio', () => from('Attio'))
    .with('clickup', () => from('ClickUp'))
    .with('google_drive', () => from('Google Drive'))
    .exhaustive();
}

function importPlanSummary(plan: ImportPlan) {
  // Tracker plans copy projects and turn issues into tasks.
  const counts = match(plan.source ?? 'notion')
    .with('notion', () => [
      t('agentSession.toCopy', { count: plan.copy }),
      ...(plan.taskLists
        ? [t('agentSession.taskLists', { count: plan.taskLists })]
        : []),
    ])
    .with('linear', 'jira', 'asana', 'clickup', () => [
      t('agentSession.tasks', { count: plan.taskLists }),
      ...(plan.copy ? [t('agentSession.projects', { count: plan.copy })] : []),
    ])
    .with('hubspot', 'attio', () => [
      t('agentSession.records', { count: plan.copy }),
    ])
    .with('google_drive', () => [t('agentSession.items', { count: plan.copy })])
    .exhaustive();
  const summary = [
    t('agentSession.importPlanReady', { import: importLabel(plan.source) }),
    ...counts,
    ...(plan.byHand ? [t('agentSession.needYou', { count: plan.byHand })] : []),
  ].join(' · ');
  return { summary, failed: false };
}

/** Counts only: an import report's error text can quote source content. */
function importSettlementSummary(report: ImportSettlement) {
  const label = { import: importLabel(report.source) };
  const heading = match(report.outcome)
    .with('completed', () => t('agentSession.importFinished', label))
    .with('failed', () => t('agentSession.importFailed', label))
    .with('cancelled', () => t('agentSession.importCancelled', label))
    .exhaustive();
  const failures = report.failureCount ?? report.failures.length;
  const summary = [
    heading,
    t('agentSession.importedOf', {
      imported: report.imported,
      planned: report.planned,
    }),
    ...(failures ? [t('agentSession.failedCount', { count: failures })] : []),
    ...(report.partialDatabaseRows
      ? [t('agentSession.partialRows', { count: report.partialDatabaseRows })]
      : []),
    ...(report.handItems.length
      ? [t('agentSession.needYou', { count: report.handItems.length })]
      : []),
  ].join(' · ');
  return {
    summary,
    failed: report.outcome === 'failed' || failures > 0,
  };
}

/** System facts stay on one line on desktop and mobile, outside messages. */
export function SessionEventRow(props: {
  event: SessionNotification;
  viewerId?: string;
  /** The host supplies navigation only when the subject can be opened. */
  onOpenReview?: (subjectId: string) => void;
}) {
  const display = () =>
    match(props.event)
      .with({ kind: 'app.connected' }, (event) => ({
        icon: Plug,
        summary: t('agentSession.appConnected', { app: event.payload.app }),
        failed: false,
        review: false,
      }))
      .with({ kind: 'review.decided' }, (event) => ({
        icon: ClipboardText,
        ...reviewSummary(event.payload, false, props.viewerId),
        review: true,
      }))
      .with({ kind: 'review.settled' }, (event) => ({
        icon: CheckCircle,
        ...('import' in event.payload
          ? importSettlementSummary(event.payload.import)
          : reviewSummary(event.payload, true, props.viewerId)),
        review: true,
      }))
      .with({ kind: 'import.planned' }, (event) => ({
        icon: DownloadSimple,
        ...importPlanSummary(event.payload),
        review: true,
      }))
      .with({ kind: 'subagent.finished' }, (event) => ({
        icon: CheckCircle,
        summary: `${event.payload.title} · ${event.payload.status}`,
        failed: event.payload.status === 'failed',
        review: false,
      }))
      .exhaustive((_unknown) => ({
        icon: Info,
        summary: t('agentSession.systemEvent'),
        failed: false,
        review: false,
      }));
  const exactTime = () => {
    const date = new Date(props.event.createdAt);
    return Number.isNaN(date.getTime())
      ? props.event.createdAt
      : date.toLocaleString(formatLocale(), {
          dateStyle: 'full',
          timeStyle: 'long',
        });
  };
  return (
    <div
      role="status"
      class="flex min-w-0 items-center gap-2 py-1 text-xs"
      classList={{
        'text-failure': display().failed,
        'text-ink-muted': !display().failed,
      }}
    >
      <span aria-hidden="true" class="size-4 shrink-0 [&>svg]:size-4">
        <Dynamic component={display().icon} />
      </span>
      <TruncatedText class="min-w-0 flex-1" text={display().summary} />
      <time
        class="shrink-0 text-ink-extra-muted"
        dateTime={props.event.createdAt}
        title={exactTime()}
      >
        {formatCompactRelativeTimestamp(props.event.createdAt)}
      </time>
      <Show when={display().review && props.onOpenReview}>
        {(open) => (
          <Button
            variant="ghost"
            size="xs"
            class="shrink-0"
            onClick={() => open()(props.event.subjectId)}
          >
            {t('agentSession.viewReview')}
          </Button>
        )}
      </Show>
    </div>
  );
}
