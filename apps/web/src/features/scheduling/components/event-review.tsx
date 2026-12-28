import { interfaceLanguage, t } from '@app/lib/i18n';
import { formatDuration } from '@core/util/duration';
import CalendarBlank from '@icon/system/regular/calendar-blank.svg';
import CalendarCheck from '@icon/system/regular/calendar-check.svg';
import Copy from '@icon/system/regular/copy.svg';
import Power from '@icon/system/regular/power.svg';
import Question from '@icon/system/regular/question.svg';
import Warning from '@icon/system/regular/warning.svg';
import { CopyButton } from '@ui';
import {
  type Component,
  createSignal,
  createUniqueId,
  For,
  type JSX,
  Show,
} from 'solid-js';
import { Dynamic } from 'solid-js/web';
import {
  DAY_UNITS,
  describeBookingValue,
  MINUTE_UNITS,
  NOTICE_UNITS,
} from '../core/booking-units';
import { configuredBookingQuestions } from '../core/event-editor';
import type {
  AvailabilitySchedule,
  EventType,
  SchedulingMember,
} from '../core/types';
import { meetingPlaceLabel } from '../core/types';
import { BookingFieldInfo } from './booking-field-info';
import { FieldError } from './fields';

type ReviewIcon = Component<{ class: string; 'aria-hidden'?: 'true' }>;

function ReviewSection(props: {
  label: string;
  icon: ReviewIcon;
  headingAction?: JSX.Element;
  children: JSX.Element;
}) {
  return (
    <section class="grid min-w-0 grid-cols-[1.25rem_minmax(0,1fr)] items-start gap-x-3">
      <Dynamic
        component={props.icon}
        class="mt-0.5 size-5 shrink-0 text-ink-muted"
        aria-hidden="true"
      />
      <div class="flex min-w-0 flex-col gap-3">
        <div class="flex min-w-0 items-center gap-0.5">
          <h4 class="min-w-0 text-sm font-normal tracking-wide text-ink-muted">
            {props.label}
          </h4>
          {props.headingAction}
        </div>
        {props.children}
      </div>
    </section>
  );
}

function ReviewValue(props: { label: string; children: JSX.Element }) {
  return (
    <div class="flex min-w-0 flex-col gap-0.5">
      <dt class="text-xs font-medium leading-relaxed text-ink-muted">
        {props.label}
      </dt>
      <dd class="min-w-0 break-words text-sm [overflow-wrap:anywhere]">
        {props.children}
      </dd>
    </div>
  );
}

export function EventReview(props: {
  draft: EventType;
  link: string;
  schedule?: AvailabilitySchedule;
  /** The connected account a personal link books on, when there is a choice. */
  account?: string;
  members: SchedulingMember[];
  team: boolean;
  active: boolean;
  saving: boolean;
  onCopyLink?: () => Promise<void>;
  statusControl?: JSX.Element;
}) {
  const [copying, setCopying] = createSignal(false);
  const [copyError, setCopyError] = createSignal('');
  const copyErrorId = createUniqueId();
  const questions = () => configuredBookingQuestions(props.draft.questions);
  const buffers = () =>
    [
      props.draft.beforeMinutes
        ? t('scheduling.beforeSummary', {
            value: describeBookingValue(
              props.draft.beforeMinutes,
              MINUTE_UNITS
            ),
          })
        : '',
      props.draft.afterMinutes
        ? t('scheduling.afterSummary', {
            value: describeBookingValue(props.draft.afterMinutes, MINUTE_UNITS),
          })
        : '',
    ]
      .filter(Boolean)
      .join(' · ');
  /** Resolves to whether the link was copied; the button checks in place. */
  const copyLink = async () => {
    if (!props.onCopyLink || copying() || props.saving) return false;
    setCopyError('');
    setCopying(true);
    try {
      await props.onCopyLink();
      return true;
    } catch {
      setCopyError(t('scheduling.couldNotCopyBookingLink'));
      return false;
    } finally {
      setCopying(false);
    }
  };
  return (
    <div class="flex min-w-0 flex-col gap-5 text-sm">
      <section class="grid min-w-0 grid-cols-[1.25rem_minmax(0,1fr)] items-start gap-x-3">
        <CalendarBlank
          class="mt-1 size-5 shrink-0 text-ink-muted"
          aria-hidden="true"
        />
        <div class="flex min-w-0 flex-col gap-4">
          <dl class="grid gap-3">
            <ReviewValue label={t('scheduling.fieldTitle')}>
              <p data-booking-review-title>{props.draft.title}</p>
            </ReviewValue>
            <ReviewValue label={t('scheduling.fieldDescription')}>
              <Show
                when={props.draft.description}
                fallback={
                  <p class="text-ink-muted">{t('scheduling.noDescription')}</p>
                }
              >
                <p class="whitespace-pre-wrap">{props.draft.description}</p>
              </Show>
            </ReviewValue>
            <ReviewValue label={t('scheduling.fieldLink')}>
              <div class="flex min-w-0 items-start gap-2">
                <span class="min-w-0 break-words [overflow-wrap:anywhere]">
                  {props.link}
                </span>
                <Show when={props.onCopyLink}>
                  <CopyButton
                    aria-label={t('scheduling.copyBookingLink')}
                    tooltip={t('scheduling.copyBookingLink')}
                    type="button"
                    variant="ghost"
                    size="icon-sm"
                    disabled={props.saving || copying() || !props.onCopyLink}
                    aria-invalid={copyError() ? true : undefined}
                    aria-describedby={copyError() ? copyErrorId : undefined}
                    class="shrink-0 aria-invalid:ring-2 aria-invalid:ring-failure/40"
                    onClick={copyLink}
                    icon={<Copy class="size-4" aria-hidden="true" />}
                  />
                </Show>
              </div>
              <FieldError id={copyErrorId} message={copyError()} />
            </ReviewValue>
          </dl>
          <dl class="mt-1 grid gap-x-8 gap-y-3 sm:grid-cols-2">
            <ReviewValue label={t('scheduling.fieldDuration')}>
              {formatDuration(props.draft.durationMinutes, interfaceLanguage())}
            </ReviewValue>
            <ReviewValue label={t('scheduling.fieldStatus')}>
              {props.active && !props.draft.requiresConfirmation
                ? t('scheduling.statusActive')
                : t('scheduling.statusPaused')}
            </ReviewValue>
            <ReviewValue label={t('schedulingExtra.accessLabel')}>
              {props.active && !props.draft.requiresConfirmation
                ? t('schedulingExtra.accessAnyone')
                : t('schedulingExtra.accessOff')}
            </ReviewValue>
            <ReviewValue label={t('scheduling.meetingLocation')}>
              {props.draft.roxCall ||
              props.draft.googleMeet ||
              props.draft.location
                ? meetingPlaceLabel(props.draft)
                : t('scheduling.noLocationSet')}
            </ReviewValue>
            <ReviewValue label={t('scheduling.availability')}>
              {props.schedule?.name ?? t('scheduling.noAvailabilitySchedule')}
            </ReviewValue>
            <Show when={props.schedule}>
              <ReviewValue label={t('scheduling.timeZone')}>
                {props.schedule?.timeZone.replaceAll('_', ' ')}
              </ReviewValue>
            </Show>
            <Show when={props.account}>
              <ReviewValue label={t('scheduling.calendarAccount')}>
                {props.account}
              </ReviewValue>
            </Show>
            <Show
              when={
                (props.draft.roxCall || props.draft.googleMeet) &&
                props.draft.location
              }
            >
              <ReviewValue label={t('scheduling.joiningInstructions')}>
                {props.draft.location}
              </ReviewValue>
            </Show>
            <Show when={props.team}>
              <ReviewValue label={t('scheduling.schedulingType')}>
                {props.draft.mode === 'roundRobin'
                  ? t('scheduling.roundRobin')
                  : t('scheduling.collective')}
              </ReviewValue>
              <ReviewValue label={t('scheduling.teamHosts')}>
                {props.draft.hosts
                  .map((id) => {
                    const member = props.members.find((item) => item.id === id);
                    return (
                      member?.name ||
                      member?.email ||
                      t('scheduling.formerTeamMember')
                    );
                  })
                  .join(', ')}
              </ReviewValue>
            </Show>
          </dl>
        </div>
      </section>
      <ReviewSection
        label={t('scheduling.questions')}
        icon={Question}
        headingAction={
          <BookingFieldInfo
            label={t('scheduling.attendeeDetails')}
            description={t('scheduling.attendeeNameEmailNote')}
          >
            <Warning class="size-3.5" aria-hidden="true" />
          </BookingFieldInfo>
        }
      >
        <Show
          when={questions().length}
          fallback={
            <p class="text-ink-muted">{t('scheduling.noCustomQuestions')}</p>
          }
        >
          <dl class="grid gap-x-8 gap-y-3 sm:grid-cols-2">
            <For each={questions()}>
              {(question) => (
                <ReviewValue label={question.label}>
                  {question.required
                    ? t('scheduling.required')
                    : t('scheduling.optional')}
                </ReviewValue>
              )}
            </For>
          </dl>
        </Show>
      </ReviewSection>
      <ReviewSection label={t('scheduling.rulesLegend')} icon={CalendarCheck}>
        <dl class="grid gap-x-8 gap-y-3 sm:grid-cols-2">
          <ReviewValue label={t('scheduling.buffersLabel')}>
            {buffers() || t('scheduling.noBuffers')}
          </ReviewValue>
          <ReviewValue label={t('scheduling.minimumNotice')}>
            {props.draft.noticeMinutes
              ? describeBookingValue(props.draft.noticeMinutes, NOTICE_UNITS)
              : t('scheduling.noMinimumNotice')}
          </ReviewValue>
          <ReviewValue label={t('scheduling.bookingWindow')}>
            {describeBookingValue(props.draft.horizonDays, DAY_UNITS)}
          </ReviewValue>
          <ReviewValue label={t('scheduling.intervalLabel')}>
            {describeBookingValue(props.draft.intervalMinutes, MINUTE_UNITS)}
          </ReviewValue>
          <ReviewValue label={t('scheduling.dailyLimitLabel')}>
            {props.draft.dailyLimit === null
              ? t('scheduling.noDailyLimit')
              : t('scheduling.dailyLimitSummary', {
                  count: props.draft.dailyLimit,
                })}
          </ReviewValue>
        </dl>
      </ReviewSection>
      <Show when={props.statusControl}>
        {(control) => (
          <ReviewSection label={t('scheduling.statusEnabled')} icon={Power}>
            {control()}
          </ReviewSection>
        )}
      </Show>
    </div>
  );
}
