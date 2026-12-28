import { t } from '@app/lib/i18n';
import ArrowUpRightIcon from '@icon/system/regular/arrow-up-right.svg';
import PlayIcon from '@icon/system/regular/play.svg';
import type { RoutinePlan } from '@service-scheduled-action/generated/schemas';
import { Button } from '@ui';
import { Show } from 'solid-js';
import { match, P } from 'ts-pattern';
import type { HistoryResource } from '../core/history';
import type {
  confirmedRun,
  PlanConfirmationState,
} from '../core/plan-confirmation';

type ConfirmedRun = ReturnType<typeof confirmedRun>;

/** What the panel says under its title. */
function statusText(
  state: PlanConfirmationState,
  outdated: boolean,
  run: ConfirmedRun | undefined
): string {
  if (outdated) return t('taskPlan.outdated');
  return match(state)
    .with({ t: 'closed', notice: P.nonNullable }, ({ notice, message }) =>
      message
        ? `${t(`taskPlan.${notice}`)} ${message}`
        : t(`taskPlan.${notice}`)
    )
    .with({ t: 'reviewing', unanswered: true }, () => t('taskPlan.unanswered'))
    .with({ t: P.union('closed', 'reviewing'), unsettled: true }, () =>
      t('taskPlan.unsettled')
    )
    .with({ t: P.union('closed', 'reviewing') }, () => t('taskPlan.hint'))
    .with({ t: 'loading' }, () => t('taskPlan.loading'))
    .with({ t: 'starting' }, () => t('taskPlan.starting'))
    .with({ t: 'started' }, () =>
      t(`taskPlan.run_${run?.outcome ?? 'unknown'}`)
    )
    .exhaustive();
}

function PlanContents(props: { plan: RoutinePlan }) {
  return (
    <ol class="grid min-w-0 gap-2">
      <li class="grid min-w-0 gap-1 rounded-lg bg-control px-3 py-2 text-sm">
        <span class="text-xs text-ink-muted">{t('taskPlan.firstStep')}</span>
        <span class="font-medium text-ink wrap-anywhere">
          {props.plan.first.title}
        </span>
        <span class="text-ink-muted wrap-anywhere">
          {props.plan.first.summary}
        </span>
        <details class="text-ink-muted">
          <summary>{t('taskPlan.showCode')}</summary>
          <pre class="max-h-60 overflow-auto whitespace-pre-wrap break-words text-xs">
            {props.plan.first.source}
          </pre>
        </details>
      </li>
      <li class="grid min-w-0 gap-1 rounded-lg bg-control px-3 py-2 text-sm">
        <span class="text-xs text-ink-muted">{t('taskPlan.secondStep')}</span>
        <p class="max-h-60 overflow-y-auto whitespace-pre-wrap text-ink wrap-anywhere">
          {props.plan.second.instructions}
        </p>
      </li>
    </ol>
  );
}

/**
 * Confirming one version of a switched-off routine for one run: its two steps
 * exactly as they would run, then how that run went.
 */
export function RoutinePlanPanel(props: {
  state: PlanConfirmationState;
  /** The routine changed since the plan was shown. */
  outdated: boolean;
  /** The confirmed run, once there is one. */
  run: ConfirmedRun | undefined;
  /** A run can't start now, e.g. while an edit saves. */
  disabled: boolean;
  /** Its payer has to agree first; shows where, further down the page. */
  onShowPayment?(): void;
  onReview(): void;
  onConfirm(): void;
  onClose(): void;
  onOpenRun(resource: HistoryResource): void;
  onHistory(): void;
}) {
  const plan = () =>
    props.state.t === 'reviewing' || props.state.t === 'starting'
      ? props.state.shown.plan
      : undefined;
  const reviewable = () =>
    props.state.t === 'closed' || props.state.t === 'started' || props.outdated;
  const resource = () =>
    props.state.t === 'started'
      ? (props.state.resource ?? props.run?.record?.resource)
      : undefined;
  /** Its run may exist without this page knowing which one it is. */
  const pointsToHistory = () =>
    match(props.state)
      .with({ t: 'started' }, { t: 'closed', notice: 'conflict' }, () => true)
      .with({ unanswered: true }, { unsettled: true }, () => true)
      .otherwise(() => false);
  return (
    <section
      aria-label={t('taskPlan.title')}
      class="grid min-w-0 gap-3 rounded-xl border border-edge-muted px-4 py-3"
    >
      <div class="flex min-w-0 flex-wrap items-center gap-3">
        <div class="grid min-w-0 flex-1 basis-56 gap-1">
          <span class="text-sm font-medium text-ink">
            {t('taskPlan.title')}
          </span>
          <span class="text-sm text-ink-muted" role="status">
            {statusText(props.state, props.outdated, props.run)}
          </span>
          <Show when={props.run?.record?.error}>
            {(error) => (
              <span class="text-sm text-failure wrap-anywhere">{error()}</span>
            )}
          </Show>
        </div>
        <div class="flex shrink-0 flex-wrap gap-2">
          <Show when={pointsToHistory()}>
            <Button variant="ghost" size="sm" onClick={() => props.onHistory()}>
              {t('taskPlan.history')}
            </Button>
          </Show>
          <Show when={resource()}>
            {(run) => (
              <Button
                variant="ghost"
                size="sm"
                onClick={() => props.onOpenRun(run())}
              >
                {t('taskPlan.openRun')}
                <ArrowUpRightIcon class="size-3" />
              </Button>
            )}
          </Show>
          <Show when={reviewable()}>
            <Button
              variant="secondary"
              size="sm"
              disabled={props.disabled}
              onClick={() => props.onReview()}
            >
              {props.state.t === 'closed' && !props.state.notice
                ? t('taskPlan.review')
                : t('taskPlan.reviewAgain')}
            </Button>
          </Show>
        </div>
      </div>
      <Show when={props.state.t !== 'started' && props.onShowPayment}>
        {(show) => (
          <div class="flex min-w-0 flex-wrap items-center gap-2 text-sm">
            <span class="min-w-0 flex-1 basis-56 text-ink">
              {t('taskPlan.paymentFirst')}
            </span>
            <Button variant="secondary" size="sm" onClick={() => show()()}>
              {t('taskPlan.showPayment')}
            </Button>
          </div>
        )}
      </Show>
      <Show when={plan()}>
        {(shown) => (
          <>
            <PlanContents plan={shown()} />
            <div class="flex flex-wrap justify-end gap-2">
              <Button
                variant="ghost"
                size="sm"
                disabled={props.state.t === 'starting'}
                onClick={() => props.onClose()}
              >
                {t('taskPlan.close')}
              </Button>
              <Button
                variant="primary"
                size="sm"
                disabled={
                  props.disabled ||
                  props.outdated ||
                  props.state.t === 'starting'
                }
                onClick={() => props.onConfirm()}
              >
                <PlayIcon class="size-3" />
                {t('taskPlan.confirm')}
              </Button>
            </div>
          </>
        )}
      </Show>
    </section>
  );
}
