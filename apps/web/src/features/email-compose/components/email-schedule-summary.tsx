import type { EmailScheduleState } from '@app/features/email-compose/primitives/email-send-schedule';
import { t } from '@app/lib/i18n';
import { formatTimeZoneAbbreviation } from '@core/util/date';
import { fireAndForget } from '@core/util/fireAndForget';
import ClockIcon from '@icon/system/regular/clock.svg';
import { Button, cn } from '@ui';
import { format } from 'date-fns/format';
import { Show, type VoidComponent } from 'solid-js';

interface EmailScheduleSummaryProps {
  state: EmailScheduleState;
  operation: 'idle' | 'committing' | 'updating' | 'cancelling';
  onSelectTime: (date: Date | null) => void | boolean;
  onCancelSchedule: () => Promise<boolean>;
  onCheckStatus?: () => Promise<void>;
}

type ScheduleSummary = {
  label: string;
  detail: string | undefined;
  actionLabel: string;
  accessibleActionLabel: string;
  action: (() => void) | undefined;
};

/** A send time with its zone, since the viewer's zone may not be the recipient's. */
function sendTimeLabel(time: Date): string {
  const zone = formatTimeZoneAbbreviation(time);
  const label = format(time, "MMM d 'at' h:mm a");
  return zone ? `${label} ${zone}` : label;
}

function describeSchedule(
  props: EmailScheduleSummaryProps
): ScheduleSummary | undefined {
  const state = props.state;
  if (state.type === 'editing') {
    if (state.intent.type === 'immediate') return undefined;
    return {
      label: t('mailCompose.scheduledSend', {
        time: sendTimeLabel(state.intent.sendTime),
      }),
      detail: undefined,
      actionLabel: t('mailCompose.cancel'),
      accessibleActionLabel: t('mailCompose.clearSendTime'),
      action: () => props.onSelectTime(null),
    };
  }
  if (
    state.deliveryStatus === 'unconfirmed' ||
    state.deliveryStatus === 'sending'
  ) {
    return {
      label:
        state.deliveryStatus === 'unconfirmed'
          ? t('mailCompose.deliveryUnconfirmed')
          : t('mailCompose.sending'),
      detail:
        state.deliveryStatus === 'unconfirmed'
          ? t('mailCompose.maybeSent')
          : t('mailCompose.deliveryStartedNoCancel'),
      actionLabel: t('mailCompose.checkStatus'),
      accessibleActionLabel: t('mailCompose.checkDeliveryStatus'),
      action: props.onCheckStatus
        ? () =>
            fireAndForget(
              props.onCheckStatus?.(),
              'email-compose-check-schedule'
            )
        : undefined,
    };
  }
  if (state.deliveryStatus === 'failed') {
    return {
      label: t('mailCompose.failedBeforeDelivery'),
      detail: t('mailCompose.cancelToReview'),
      actionLabel: t('mailCompose.restoreDraft'),
      accessibleActionLabel: t('mailCompose.restoreFailedDraft'),
      action: () =>
        fireAndForget(
          props.onCancelSchedule(),
          'email-compose-cancel-schedule'
        ),
    };
  }
  if (state.proposedTime) {
    return {
      label: t('mailCompose.scheduledForConfirmed', {
        time: sendTimeLabel(state.confirmedTime),
      }),
      detail: t('mailCompose.updatePending', {
        time: sendTimeLabel(state.proposedTime),
      }),
      actionLabel: t('mailCompose.cancelChange'),
      accessibleActionLabel: t('mailCompose.cancelScheduleChange'),
      action: () => props.onSelectTime(null),
    };
  }
  return {
    label: t('mailCompose.scheduledForConfirmed', {
      time: sendTimeLabel(state.confirmedTime),
    }),
    detail: undefined,
    actionLabel: t('mailCompose.cancel'),
    accessibleActionLabel: t('mailCompose.cancelScheduledSend'),
    action: () => fireAndForget(props.onCancelSchedule(), 'email-compose'),
  };
}

function ScheduleSummaryLabel(props: {
  summary: ScheduleSummary;
  class?: string;
}) {
  return (
    <div
      role="status"
      data-testid="schedule-summary-label"
      class={cn('min-w-0 leading-tight', props.class)}
      title={
        props.summary.detail
          ? `${props.summary.label}. ${props.summary.detail}`
          : props.summary.label
      }
    >
      <div class="truncate text-ink-muted">{props.summary.label}</div>
      <Show when={props.summary.detail}>
        {(detail) => (
          <div class="truncate text-ink-extra-muted">{detail()}</div>
        )}
      </Show>
    </div>
  );
}

function ScheduleSummaryAction(props: {
  summary: ScheduleSummary;
  operation: EmailScheduleSummaryProps['operation'];
}) {
  return (
    <Show when={props.summary.action}>
      <Button
        variant="ghost"
        size="sm"
        aria-label={props.summary.accessibleActionLabel}
        tooltip={props.summary.accessibleActionLabel}
        disabled={props.operation !== 'idle'}
        onClick={props.summary.action}
      >
        {props.operation === 'cancelling'
          ? t('mailCompose.cancelling')
          : props.summary.actionLabel}
      </Button>
    </Show>
  );
}

/** The send time and its Cancel together, for toolbars with no room for a bar. */
export const EmailScheduleSummary: VoidComponent<EmailScheduleSummaryProps> = (
  props
) => (
  <Show when={describeSchedule(props)}>
    {(summary) => (
      <div
        data-testid="schedule-summary"
        class="mr-auto flex min-w-0 flex-auto items-center gap-1 pr-2 text-xs"
      >
        <ScheduleSummaryLabel summary={summary()} />
        <ScheduleSummaryAction
          summary={summary()}
          operation={props.operation}
        />
      </div>
    )}
  </Show>
);

/**
 * A full-width bar under the composer: the send time on the left and its
 * Cancel at the far edge, so neither competes with the toolbar for room.
 * `class` supplies the surface the bar attaches to.
 */
export const EmailScheduleBar: VoidComponent<
  EmailScheduleSummaryProps & { class?: string }
> = (props) => (
  <Show when={describeSchedule(props)}>
    {(summary) => (
      <div
        data-testid="schedule-summary"
        class={cn(
          'flex min-w-0 items-center gap-2 bg-[color-mix(in_oklch,var(--color-surface-1)_40%,var(--color-surface-2))] text-xs',
          props.class
        )}
      >
        <ClockIcon class="size-3.5 shrink-0 text-accent" aria-hidden="true" />
        <ScheduleSummaryLabel summary={summary()} class="flex-1" />
        <ScheduleSummaryAction
          summary={summary()}
          operation={props.operation}
        />
      </div>
    )}
  </Show>
);
