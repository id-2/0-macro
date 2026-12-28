import { formatLocale, interfaceLanguage, t } from '@app/lib/i18n';
import { DatePickerUI } from '@core/component/DatePicker/DatePickerUI';
import { isModality } from '@core/mobile/inputModality';
import { WEEKDAY_OPTIONS } from '@core/util/cron';
import { parseTime } from '@core/util/dateSearch/parseTime';
import { useDateSearch } from '@core/util/dateSearch/useDateSearch';
import CalendarIcon from '@icon/system/regular/calendar-blank.svg';
import CaretLeftIcon from '@icon/system/regular/caret-left.svg';
import CaretRightIcon from '@icon/system/regular/caret-right.svg';
import CheckIcon from '@icon/system/regular/check.svg';
import type {
  ConfirmSponsorshipRequest,
  RevokeSponsorshipRequest,
  SponsorshipView,
} from '@service-scheduled-action/sponsorship';
import { Button, cn, Input, Tabs } from '@ui';
import { addDays, format } from 'date-fns';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  type JSX,
  on,
  onMount,
  type Ref,
  Show,
} from 'solid-js';
import { formatDateTime } from '../core/routine-draft';
import {
  type ScheduleTriggerDraft,
  triggerFrequencies,
} from '../core/routine-triggers';
import { parseRecurringSchedule } from '../core/schedule-language';

const timezones = Intl.supportedValuesOf('timeZone');

function zoneLabel(zone: string) {
  return zone.replace(/_/g, ' ');
}

/** A stored `HH:mm` time as people read it, e.g. "9:00 AM". */
function clockTime(time: string) {
  const date = new Date(`2000-01-01T${time}`);
  return Number.isFinite(date.getTime())
    ? date.toLocaleTimeString(formatLocale(), {
        hour: 'numeric',
        minute: '2-digit',
      })
    : time;
}

type DayNumber = 1 | 2 | 3 | 4 | 5 | 6 | 7;

const dayNumber = (value: string) => Number(value) as DayNumber;

/** A day's button: one letter in English, and the usual two in Russian. */
function weekdayLetter(day: DayNumber) {
  const name = t(`routinesUi.day_${day}`);
  return interfaceLanguage() === 'en' ? name[0] : name;
}

/** A date and time of a one-off run, with its year once it is chosen. */
function shortDateTime(date: Date, year = false) {
  return date.toLocaleString(formatLocale(), {
    ...(year ? { year: 'numeric' } : {}),
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  });
}

/** A labelled field of a trigger panel. */
function Field(props: {
  label: string;
  children: JSX.Element;
  class?: string;
}) {
  return (
    <div class={cn('grid min-w-0 gap-1.5', props.class)}>
      <span class="text-xs font-medium text-ink-muted">{props.label}</span>
      {props.children}
    </div>
  );
}

/** Macro's natural date search and calendar, rendered inline in the trigger panel. */
function RunOnceSettings(props: {
  trigger: ScheduleTriggerDraft;
  onChange: (patch: Partial<ScheduleTriggerDraft>) => void;
}) {
  let inputRef: HTMLInputElement | undefined;
  // Typing is on intent on a phone, where the keyboard covers the panel.
  onMount(() => {
    if (!isModality('touch')) inputRef?.focus();
  });
  const [search, setSearch] = createSignal('');
  const [calendar, setCalendar] = createSignal(false);
  const dates = useDateSearch({
    query: () =>
      search()
        .trim()
        .replace(/^in\s+/i, ''),
    defaultTime: { hours: 9, minutes: 0 },
  });
  const options = () =>
    dates().filter((option) => option.date.getTime() > Date.now());
  const selected = () => {
    const date = new Date(props.trigger.onceAt);
    return Number.isFinite(date.getTime()) ? date : undefined;
  };
  const tomorrow = addDays(new Date(), 1);
  tomorrow.setHours(9, 0, 0, 0);
  return (
    <div class="grid gap-2">
      <Show
        when={!calendar()}
        fallback={
          <>
            <Button
              variant="ghost"
              size="sm"
              class="justify-self-start"
              onClick={() => setCalendar(false)}
            >
              <CaretLeftIcon class="size-3.5" />
              {t('routinesUi.typeADateInstead')}
            </Button>
            <div class="[&>div]:w-full [&>div]:p-0">
              <DatePickerUI
                value={selected() ?? tomorrow}
                showTimePicker
                disablePriorToDate={new Date()}
                onChange={(date) => {
                  props.onChange({ onceAt: date.toISOString() });
                  setCalendar(false);
                }}
              />
            </div>
          </>
        }
      >
        <Input
          ref={inputRef}
          aria-label={t('routinesUi.runOnceDate')}
          placeholder={t('routinesUi.tomorrow9amIn2Hours')}
          value={search()}
          onInput={(e) => setSearch(e.currentTarget.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && options()[0]) {
              e.preventDefault();
              props.onChange({ onceAt: options()[0].date.toISOString() });
            }
          }}
        />
        <div
          class="-mx-1.5 grid gap-0.5"
          aria-label={t('routinesUi.suggestedDates')}
        >
          <For each={options()}>
            {(option) => (
              <button
                type="button"
                aria-pressed={selected()?.getTime() === option.date.getTime()}
                class="flex min-h-8 flex-col rounded-lg px-2 py-1.5 text-left text-sm outline-none hover:bg-ink/5 focus-visible:bg-ink/5 aria-pressed:bg-ink/5 touch:min-h-11"
                onClick={() =>
                  props.onChange({ onceAt: option.date.toISOString() })
                }
              >
                <span>{option.displayText}</span>
                <span class="text-xs text-ink-muted">
                  {shortDateTime(option.date)}
                </span>
              </button>
            )}
          </For>
          <Show when={search() && !options().length}>
            <p class="px-2 py-1.5 text-xs text-ink-muted">
              {t('routinesUi.tryTomorrow9amOrPickADate')}
            </p>
          </Show>
          <button
            type="button"
            class="flex min-h-8 items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm outline-none hover:bg-ink/5 focus-visible:bg-ink/5 touch:min-h-11"
            onClick={() => setCalendar(true)}
          >
            <CalendarIcon class="size-4 shrink-0 text-ink-muted" />
            {t('routinesUi.customDateAndTime')}
          </button>
        </div>
      </Show>
      <p role="status" class="text-xs leading-4 text-ink-muted">
        <Show
          when={selected()}
          fallback={t('routinesUi.runsOnceInZone', {
            zone: zoneLabel(props.trigger.timezone),
          })}
        >
          {(date) => (
            <>
              {t('routinesUi.runOn')} {shortDateTime(date(), true)} ·{' '}
              {zoneLabel(props.trigger.timezone)}
            </>
          )}
        </Show>
      </p>
    </div>
  );
}

function RecurringSettings(props: {
  trigger: ScheduleTriggerDraft;
  onChange: (patch: Partial<ScheduleTriggerDraft>) => void;
}) {
  let inputRef: HTMLInputElement | undefined;
  // Typing is on intent on a phone, where the keyboard covers the panel.
  onMount(() => {
    if (!isModality('touch')) inputRef?.focus();
  });
  const [choosingZone, setChoosingZone] = createSignal(false);
  let zoneButton: HTMLButtonElement | undefined;
  const [words, setWords] = createSignal('');
  const parsed = () => parseRecurringSchedule(words());
  const [timeText, setTimeText] = createSignal(clockTime(props.trigger.time));
  const describe = (text: string) => {
    setWords(text);
    const parts = parseRecurringSchedule(text);
    if (!parts) return;
    props.onChange(parts);
    setTimeText(clockTime(parts.time));
  };
  const hasTime = () =>
    props.trigger.frequency !== 'hour' && props.trigger.frequency !== 'custom';
  return (
    <Show
      when={choosingZone()}
      fallback={
        <div class="grid gap-3.5">
          <Field label={t('routinesUi.describeIt')}>
            <div class="relative">
              <Input
                ref={inputRef}
                aria-label={t('routinesUi.describeSchedule')}
                placeholder="every weekday at 9am"
                value={words()}
                onInput={(e) => describe(e.currentTarget.value)}
                class="pr-8"
              />
              <Show when={parsed()}>
                <CheckIcon
                  aria-label={t('routinesUi.understood')}
                  class="pointer-events-none absolute right-3 top-1/2 size-3.5 -translate-y-1/2 text-success"
                />
              </Show>
            </div>
            <Show when={words() && !parsed()}>
              <span class="text-xs text-ink-muted">
                {t('routinesUi.tryEveryDayAt9amOrSet')}
              </span>
            </Show>
          </Field>
          <Field label={t('routinesUi.repeat')}>
            <Tabs
              aria-label={t('routinesUi.repeat')}
              size="sm"
              options={triggerFrequencies
                .filter((item) => item.value !== 'once')
                .map((item) => ({
                  value: item.value,
                  label: item.value === 'custom' ? 'Cron' : item.label,
                }))}
              value={props.trigger.frequency}
              onChange={(frequency) => {
                setWords('');
                props.onChange({ frequency });
              }}
            />
          </Field>
          <Show when={props.trigger.frequency === 'week'}>
            <Field label={t('routinesUi.on')}>
              <div
                class="flex gap-1.5"
                role="group"
                aria-label={t('routinesUi.daysOfTheWeek')}
              >
                <For each={WEEKDAY_OPTIONS}>
                  {(day) => (
                    <Button
                      // A chosen day reads at a glance, as selected pills do.
                      variant={
                        props.trigger.daysOfWeek.includes(day.value)
                          ? 'primary'
                          : 'secondary'
                      }
                      size="icon-sm"
                      class="text-xxs"
                      aria-label={t(
                        `routinesUi.dayFull_${dayNumber(day.value)}`
                      )}
                      aria-pressed={props.trigger.daysOfWeek.includes(
                        day.value
                      )}
                      onClick={() =>
                        props.onChange({
                          daysOfWeek: props.trigger.daysOfWeek.includes(
                            day.value
                          )
                            ? props.trigger.daysOfWeek.filter(
                                (value) => value !== day.value
                              )
                            : [...props.trigger.daysOfWeek, day.value],
                        })
                      }
                    >
                      {weekdayLetter(dayNumber(day.value))}
                    </Button>
                  )}
                </For>
              </div>
            </Field>
          </Show>
          <Show when={props.trigger.frequency === 'custom'}>
            <Field label={t('routinesUi.cronExpression')}>
              <Input
                aria-label={t('routinesUi.cronExpression')}
                value={props.trigger.cron}
                onInput={(e) => props.onChange({ cron: e.currentTarget.value })}
                class="font-mono"
              />
              <span class="text-xs leading-4 text-ink-muted">
                {t('routinesUi.secondsMinutesHoursDayMonthWeekdayOptional')}
              </span>
            </Field>
          </Show>
          <div class="grid grid-cols-2 gap-2.5">
            <Show when={props.trigger.frequency === 'month'}>
              <Field label={t('routinesUi.dayOfMonth')} class="col-span-2">
                <Input
                  type="number"
                  min="1"
                  max="31"
                  aria-label={t('routinesUi.dayOfMonth')}
                  value={props.trigger.dayOfMonth}
                  onInput={(e) =>
                    props.onChange({ dayOfMonth: e.currentTarget.value })
                  }
                />
              </Field>
            </Show>
            <Show when={hasTime()}>
              <Field label={t('routinesUi.at')}>
                <Input
                  aria-label={t('routinesUi.runTime')}
                  placeholder={clockTime('09:00')}
                  value={timeText()}
                  onInput={(e) => {
                    const text = e.currentTarget.value;
                    setTimeText(text);
                    const parsed = parseTime(text);
                    const time =
                      parsed && !parsed.rest
                        ? `${String(parsed.time.hours).padStart(2, '0')}:${String(parsed.time.minutes).padStart(2, '0')}`
                        : text;
                    props.onChange({ time });
                  }}
                />
              </Field>
            </Show>
            <Field
              label={t('routinesUi.timeZone')}
              class={hasTime() ? undefined : 'col-span-2'}
            >
              <Button
                ref={zoneButton}
                variant="outline"
                size="md"
                aria-label={t('routinesUi.timeZoneZone', {
                  zone: zoneLabel(props.trigger.timezone),
                })}
                class="w-full justify-between"
                onClick={() => setChoosingZone(true)}
              >
                <span class="min-w-0 truncate">
                  {zoneLabel(props.trigger.timezone)}
                </span>
                <CaretRightIcon class="size-3 shrink-0" />
              </Button>
            </Field>
          </div>
        </div>
      }
    >
      <TimezoneChoices
        value={props.trigger.timezone}
        onChange={(timezone) => {
          props.onChange({ timezone });
          setChoosingZone(false);
          queueMicrotask(() => zoneButton?.focus());
        }}
        onBack={() => {
          setChoosingZone(false);
          queueMicrotask(() => zoneButton?.focus());
        }}
      />
    </Show>
  );
}

function TimezoneChoices(props: {
  value: string;
  onChange: (value: string) => void;
  onBack: () => void;
}) {
  let inputRef: HTMLInputElement | undefined;
  onMount(() => inputRef?.focus());
  const [search, setSearch] = createSignal('');
  const options = () =>
    [...new Set([props.value, 'UTC', ...timezones])].filter((zone) =>
      zoneLabel(zone).toLowerCase().includes(search().trim().toLowerCase())
    );
  return (
    <div class="grid gap-2">
      <Button
        variant="ghost"
        size="sm"
        class="justify-self-start"
        onClick={props.onBack}
      >
        <CaretLeftIcon class="size-3.5" />
        {t('routinesUi.backToSchedule')}
      </Button>
      <Input
        ref={inputRef}
        aria-label={t('routinesUi.searchTimeZones')}
        placeholder={t('routinesUi.searchTimeZones2')}
        value={search()}
        onInput={(e) => setSearch(e.currentTarget.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && options()[0]) {
            e.preventDefault();
            props.onChange(options()[0]);
          }
        }}
      />
      <div
        class="-mx-1.5 max-h-56 overflow-y-auto"
        aria-label={t('routinesUi.timeZones')}
      >
        <For each={options()}>
          {(zone) => (
            <button
              type="button"
              aria-pressed={zone === props.value}
              class="flex min-h-8 w-full items-center justify-between gap-2 rounded-lg px-2 py-1.5 text-left text-sm outline-none hover:bg-ink/5 focus-visible:bg-ink/5 touch:min-h-11"
              onClick={() => props.onChange(zone)}
            >
              {zoneLabel(zone)}
              <Show when={zone === props.value}>
                <CheckIcon class="size-3.5 shrink-0 text-ink-muted" />
              </Show>
            </button>
          )}
        </For>
        <Show when={!options().length}>
          <p class="p-2 text-xs text-ink-muted">
            {t('routinesUi.noMatchingTimeZones')}
          </p>
        </Show>
      </div>
    </div>
  );
}

function formatMicroUsd(microUsd: number): string {
  const dollars = microUsd / 1_000_000;
  return dollars.toFixed(2);
}

function sponsorshipStatusLabel(status: SponsorshipView['status']): string {
  switch (status) {
    case 'confirmed':
      return t('routinesUi.payConfirmed');
    case 'unconfirmed':
      return t('routinesUi.payRequired');
    case 'paused':
      return t('routinesUi.payPaused');
    case 'revoked':
      return t('routinesUi.payRevoked');
    case 'superseded':
      return t('routinesUi.paySuperseded');
    case 'not_required':
      return t('routinesUi.payNotRequired');
  }
}

export function RoutineSponsorshipConsent(props: {
  view: SponsorshipView;
  pending: boolean;
  onConfirm(body: ConfirmSponsorshipRequest): void;
  onRevoke(body?: RevokeSponsorshipRequest): void;
  ref?: Ref<HTMLElement>;
}) {
  const [ceilingUsd, setCeilingUsd] = createSignal(
    formatMicroUsd(props.view.ceilingMicroUsd || 5_000_000)
  );
  const [endsAtLocal, setEndsAtLocal] = createSignal(
    props.view.term.endsAt
      ? format(new Date(props.view.term.endsAt), "yyyy-MM-dd'T'HH:mm")
      : ''
  );
  const [validationError, setValidationError] = createSignal<string | null>(
    null
  );
  // New terms fill the fields. Reading the same ones again, as after a refused
  // confirmation, keeps what the person typed.
  const agreement = createMemo(
    () => `${props.view.jobId}:${props.view.termsVersion ?? ''}`
  );
  createEffect(
    on(
      agreement,
      () => {
        setCeilingUsd(formatMicroUsd(props.view.ceilingMicroUsd || 5_000_000));
        setEndsAtLocal(
          props.view.term.endsAt
            ? format(new Date(props.view.term.endsAt), "yyyy-MM-dd'T'HH:mm")
            : ''
        );
      },
      { defer: true }
    )
  );

  const handleConfirm = () => {
    const parsedDollars = Number(ceilingUsd());
    if (!Number.isFinite(parsedDollars) || parsedDollars <= 0) {
      setValidationError(t('routinesUi.payCeilingInvalid'));
      return;
    }
    const ceilingMicroUsd = Math.round(parsedDollars * 1_000_000);
    if (ceilingMicroUsd <= 0) {
      setValidationError(t('routinesUi.payCeilingInvalid'));
      return;
    }
    const rawEndsAt = endsAtLocal().trim();
    let endsAt: string | undefined;
    if (rawEndsAt) {
      const parsedDate = new Date(rawEndsAt);
      if (Number.isNaN(parsedDate.getTime()) || parsedDate <= new Date()) {
        setValidationError(t('routinesUi.payDateInvalid'));
        return;
      }
      endsAt = parsedDate.toISOString();
    }
    setValidationError(null);
    props.onConfirm({
      ceilingMicroUsd,
      endsAt,
      scopeDigest: props.view.scopeDigest,
    });
  };

  return (
    <section
      ref={props.ref}
      tabIndex={-1}
      aria-label={t('routinesUi.payConsent')}
      class="grid min-w-0 gap-3 rounded-xl border border-edge-muted bg-control/40 px-4 py-3 text-sm"
    >
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="grid min-w-0 gap-0.5">
          <span class="text-sm font-medium text-ink">
            {t('routinesUi.payTitle')}{' '}
            <span>{props.view.jobName || t('routinesUi.payUntitled')}</span>
          </span>
          <span class="text-xs text-ink-muted">
            {t('routinesUi.payStatus')}{' '}
            {sponsorshipStatusLabel(props.view.status)}
            {props.view.termsVersion !== undefined
              ? ` · ${t('routinesUi.payTerms', { version: props.view.termsVersion })}`
              : ''}
            {` · ${t('routinesUi.payMembership', { generation: props.view.membershipGeneration })}`}
          </span>
        </div>
        <span class="rounded-md bg-ink/5 px-2 py-0.5 text-xs text-ink-muted">
          {t('routinesUi.payPayer')} {props.view.payerUserId}
        </span>
      </div>

      <Show when={props.view.pauseReasonMessage}>
        {(message) => (
          <p
            role="status"
            class="rounded-lg border border-failure/30 bg-failure-bg px-3 py-2 text-xs text-ink"
          >
            {message()}
          </p>
        )}
      </Show>

      <div class="grid gap-2 text-xs text-ink-muted">
        <div class="grid gap-1">
          <span class="font-medium text-ink">{t('routinesUi.payActions')}</span>
          <ul class="grid gap-1">
            <For each={props.view.actions}>
              {(action) => (
                <li class="flex flex-wrap items-center justify-between gap-2">
                  <span class="text-ink">{action.title}</span>
                  <span>
                    {action.kind}
                    {action.target ? ` (${action.target})` : ''}
                    {action.paid
                      ? ` · ${t('routinesUi.payPaid')}`
                      : ` · ${t('routinesUi.payFree')}`}
                  </span>
                </li>
              )}
            </For>
          </ul>
        </div>

        <div class="grid gap-0.5">
          <span class="font-medium text-ink">
            {t('routinesUi.payConditions')}
          </span>
          <span>
            {props.view.triggerConditions.description}
            {props.view.triggerConditions.hasConditions
              ? ` (${t('routinesUi.payAiCheck')})`
              : ''}
          </span>
        </div>

        <div class="grid gap-0.5">
          <span class="font-medium text-ink">{t('routinesUi.payTerm')}</span>
          <span>
            {t('routinesUi.payStarts', {
              date: formatDateTime(props.view.term.startsAt),
            })}
            {props.view.term.endsAt
              ? ` · ${t('routinesUi.payEnds', { date: formatDateTime(props.view.term.endsAt) })}`
              : ` · ${t('routinesUi.payNoEnd')}`}
          </span>
        </div>
      </div>

      <div class="grid gap-2 @[34rem]/routine:grid-cols-2">
        <label class="grid gap-1 text-xs text-ink-muted">
          <span>{t('routinesUi.payCeiling')}</span>
          <Input
            aria-label={t('routinesUi.payCeiling')}
            type="number"
            min="0.01"
            step="0.50"
            value={ceilingUsd()}
            onInput={(e) => setCeilingUsd(e.currentTarget.value)}
          />
        </label>
        <label class="grid gap-1 text-xs text-ink-muted">
          <span>{t('routinesUi.payTermEndOptional')}</span>
          <Input
            aria-label={t('routinesUi.payTermEnd')}
            type="datetime-local"
            value={endsAtLocal()}
            onInput={(e) => setEndsAtLocal(e.currentTarget.value)}
          />
        </label>
      </div>

      <Show when={validationError()}>
        {(err) => (
          <p role="alert" class="text-xs text-failure">
            {err()}
          </p>
        )}
      </Show>

      <div class="flex flex-wrap gap-2">
        <Button size="sm" disabled={props.pending} onClick={handleConfirm}>
          {props.view.termsVersion !== undefined
            ? t('routinesUi.payReconfirm')
            : t('routinesUi.payConfirm')}
        </Button>
        <Show
          when={
            props.view.status === 'confirmed' || props.view.status === 'paused'
          }
        >
          <Button
            variant="secondary"
            size="sm"
            disabled={props.pending}
            onClick={() => props.onRevoke({})}
          >
            {t('routinesUi.payRevoke')}
          </Button>
        </Show>
      </div>
    </section>
  );
}

export function RoutineScheduleSettings(props: {
  trigger: ScheduleTriggerDraft;
  onChange: (patch: Partial<ScheduleTriggerDraft>) => void;
  sponsorship?: {
    view: SponsorshipView;
    pending: boolean;
    onConfirm(body: ConfirmSponsorshipRequest): void;
    onRevoke(body?: RevokeSponsorshipRequest): void;
  };
}) {
  return (
    <div class="grid gap-3">
      <Show
        when={props.trigger.frequency === 'once'}
        fallback={<RecurringSettings {...props} />}
      >
        <RunOnceSettings {...props} />
      </Show>
      <Show when={props.sponsorship}>
        {(consent) => (
          <RoutineSponsorshipConsent
            view={consent().view}
            pending={consent().pending}
            onConfirm={consent().onConfirm}
            onRevoke={consent().onRevoke}
          />
        )}
      </Show>
    </div>
  );
}
