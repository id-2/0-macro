import { formatLocale, t } from '@app/lib/i18n';
import ArrowSquareOutIcon from '@icon/system/regular/arrow-square-out.svg';
import CalendarBlankIcon from '@icon/system/regular/calendar-blank.svg';
import CaretLeftIcon from '@icon/system/regular/caret-left.svg';
import CaretRightIcon from '@icon/system/regular/caret-right.svg';
import GlobeIcon from '@icon/system/regular/globe.svg';
import type { SharedCalendarOccurrence } from '@service-email/calendar-sharing';
import { Button, cn } from '@ui';
import { addDays, startOfWeek } from 'date-fns';
import { createMemo, createSignal, For, Show } from 'solid-js';
import { usePublicCalendarFeedQuery } from './queries';
import { buildBookingProfileUrl } from './ShareCalendarDialog';

const START_HOUR = 7;
const END_HOUR = 22;
const HOUR_HEIGHT_PX = 48;
const HOURS = Array.from(
  { length: END_HOUR - START_HOUR },
  (_, index) => START_HOUR + index
);

function startOfMondayWeek(date: Date): Date {
  return startOfWeek(date, { weekStartsOn: 1 });
}

function sameLocalDay(a: Date, b: Date): boolean {
  return (
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate()
  );
}

function formatDayKey(date: Date): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, '0');
  const day = String(date.getDate()).padStart(2, '0');
  return `${year}-${month}-${day}`;
}

function formatHourLabel(hour: number): string {
  return `${String(hour).padStart(2, '0')}:00`;
}

function formatTimeRange(start: Date, end: Date): string {
  const formatter = new Intl.DateTimeFormat(formatLocale(), {
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  });
  return `${formatter.format(start)}–${formatter.format(end)}`;
}

function positionForDay(
  occ: SharedCalendarOccurrence,
  day: Date
): { top: number; height: number; start: Date; end: Date } | null {
  if (!occ.startsAt || !occ.endsAt) return null;
  const start = new Date(occ.startsAt);
  const end = new Date(occ.endsAt);
  if (Number.isNaN(start.getTime()) || Number.isNaN(end.getTime())) return null;

  const dayStart = new Date(
    day.getFullYear(),
    day.getMonth(),
    day.getDate(),
    START_HOUR,
    0,
    0
  );
  const dayEnd = new Date(
    day.getFullYear(),
    day.getMonth(),
    day.getDate(),
    END_HOUR,
    0,
    0
  );
  if (end <= dayStart || start >= dayEnd) return null;

  const clampedStart = start < dayStart ? dayStart : start;
  const clampedEnd = end > dayEnd ? dayEnd : end;
  const startMinutes =
    (clampedStart.getTime() - dayStart.getTime()) / (60 * 1000);
  const durationMinutes = Math.max(
    20,
    (clampedEnd.getTime() - clampedStart.getTime()) / (60 * 1000)
  );
  return {
    top: (startMinutes / 60) * HOUR_HEIGHT_PX,
    height: (durationMinutes / 60) * HOUR_HEIGHT_PX,
    start,
    end,
  };
}

export function PublicCalendarPage(props: { token: string }) {
  const [weekStart, setWeekStart] = createSignal<Date>(
    startOfMondayWeek(new Date())
  );
  const today = new Date();

  const days = createMemo(() =>
    Array.from({ length: 7 }, (_, idx) => addDays(weekStart(), idx))
  );

  const windowStartIso = createMemo(() => weekStart().toISOString());
  const windowEndIso = createMemo(() => addDays(weekStart(), 7).toISOString());

  const feedQuery = usePublicCalendarFeedQuery(
    () => props.token,
    windowStartIso,
    windowEndIso
  );

  const weekRangeLabel = createMemo(() => {
    const start = weekStart();
    const end = addDays(start, 6);
    return new Intl.DateTimeFormat(formatLocale(), {
      day: 'numeric',
      month: 'long',
      year: 'numeric',
    }).formatRange(start, end);
  });

  const timeZone = () =>
    feedQuery.data?.calendarTimeZone ||
    Intl.DateTimeFormat().resolvedOptions().timeZone;

  const allDayForDay = (day: Date): SharedCalendarOccurrence[] => {
    const key = formatDayKey(day);
    return (feedQuery.data?.occurrences ?? []).filter(
      (occ) =>
        !occ.startsAt &&
        occ.startDate !== null &&
        occ.startDate <= key &&
        (occ.endDate === null || key < occ.endDate)
    );
  };

  const timedForDay = (day: Date) =>
    (feedQuery.data?.occurrences ?? [])
      .map((occ) => {
        const pos = positionForDay(occ, day);
        return pos ? { occ, pos } : null;
      })
      .filter((entry): entry is NonNullable<typeof entry> => entry !== null);

  return (
    <div class="min-h-screen bg-surface-canvas text-ink flex flex-col">
      <header class="border-b border-edge bg-surface px-4 sm:px-6 py-4">
        <div class="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4">
          <div class="flex items-center gap-3 min-w-0">
            <div class="flex size-9 shrink-0 items-center justify-center rounded-xl bg-accent/15 text-accent">
              <CalendarBlankIcon class="size-5" />
            </div>
            <div class="min-w-0">
              <h1 class="truncate text-lg font-semibold text-ink">
                {feedQuery.data?.calendarName ??
                  t('calendar.publicCalendarTitle')}
              </h1>
              <div class="flex flex-wrap items-center gap-2 text-xs text-ink-muted">
                <span>
                  {feedQuery.data?.showEventTitles
                    ? t('calendar.publicCalendarModeTitles')
                    : t('calendar.publicCalendarModeBusyOnly')}
                </span>
                <span>·</span>
                <span class="inline-flex items-center gap-1">
                  <GlobeIcon class="size-3.5" />
                  {timeZone()}
                </span>
              </div>
            </div>
          </div>

          <div class="flex flex-wrap items-center gap-2">
            <div class="inline-flex items-center rounded-lg border border-edge bg-surface p-0.5">
              <Button
                type="button"
                variant="ghost"
                size="icon-sm"
                aria-label={t('calendar.previousWeek')}
                onClick={() => setWeekStart((d) => addDays(d, -7))}
              >
                <CaretLeftIcon class="size-4" />
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={() => setWeekStart(startOfMondayWeek(new Date()))}
              >
                {t('calendar.today')}
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="icon-sm"
                aria-label={t('calendar.nextWeek')}
                onClick={() => setWeekStart((d) => addDays(d, 7))}
              >
                <CaretRightIcon class="size-4" />
              </Button>
            </div>

            <Show when={feedQuery.data?.bookingProfileId}>
              {(profileId) => (
                <a
                  href={buildBookingProfileUrl(profileId())}
                  class="inline-flex h-9 items-center gap-1.5 rounded-lg bg-accent px-3.5 text-sm font-medium text-accent-contrast hover:opacity-90 transition-opacity"
                >
                  <span>{t('calendar.publicCalendarBookCta')}</span>
                  <ArrowSquareOutIcon class="size-4" />
                </a>
              )}
            </Show>
          </div>
        </div>
      </header>

      <main class="mx-auto w-full max-w-6xl flex-1 px-4 sm:px-6 py-5">
        <Show
          when={!feedQuery.isError}
          fallback={
            <div class="mx-auto mt-16 max-w-md rounded-2xl border border-edge bg-surface p-8 text-center">
              <div class="mx-auto mb-3 flex size-12 items-center justify-center rounded-full bg-surface-muted text-ink-muted">
                <CalendarBlankIcon class="size-6" />
              </div>
              <h2 class="text-base font-semibold text-ink">
                {t('calendar.publicCalendarNotFoundTitle')}
              </h2>
              <p class="mt-2 text-sm text-ink-muted">
                {t('calendar.publicCalendarNotFoundDescription')}
              </p>
            </div>
          }
        >
          <div class="mb-3 flex items-center justify-between">
            <div class="text-sm font-medium text-ink">{weekRangeLabel()}</div>
            <Show when={feedQuery.isFetching}>
              <span class="text-xs text-ink-muted">
                {t('calendar.publicCalendarLoading')}
              </span>
            </Show>
          </div>

          <div class="overflow-x-auto rounded-xl border border-edge bg-surface">
            <div class="min-w-[740px]">
              {/* Day headers */}
              <div class="grid grid-cols-[64px_repeat(7,minmax(0,1fr))] border-b border-edge">
                <div class="p-2 text-xxs text-ink-muted" />
                <For each={days()}>
                  {(day) => {
                    const isWeekend = day.getDay() === 0 || day.getDay() === 6;
                    const isToday = sameLocalDay(day, today);
                    const weekday = new Intl.DateTimeFormat(formatLocale(), {
                      weekday: 'short',
                    }).format(day);
                    return (
                      <div
                        class={cn(
                          'border-l border-edge px-2 py-2.5 text-center',
                          isWeekend && 'bg-surface-muted/50'
                        )}
                      >
                        <div class="text-xs uppercase text-ink-muted">
                          {weekday}
                        </div>
                        <div
                          class={cn(
                            'mx-auto mt-1 inline-flex size-7 items-center justify-center rounded-full text-sm font-semibold tabular-nums',
                            isToday
                              ? 'bg-accent text-accent-contrast'
                              : 'text-ink'
                          )}
                        >
                          {day.getDate()}
                        </div>
                      </div>
                    );
                  }}
                </For>
              </div>

              {/* All-day strip */}
              <div class="grid grid-cols-[64px_repeat(7,minmax(0,1fr))] border-b border-edge">
                <div class="px-2 py-1.5 text-right text-xxs text-ink-muted">
                  {t('calendar.allDay')}
                </div>
                <For each={days()}>
                  {(day) => (
                    <div class="border-l border-edge p-1 flex flex-col gap-1 min-h-7">
                      <For each={allDayForDay(day)}>
                        {(occ) => (
                          <div class="truncate rounded bg-accent/15 px-1.5 py-0.5 text-xxs font-medium text-ink">
                            {occ.isBusyOnly
                              ? t('calendar.shareBusyBlock')
                              : (occ.title ?? t('calendar.shareBusyBlock'))}
                          </div>
                        )}
                      </For>
                    </div>
                  )}
                </For>
              </div>

              {/* Timed week grid */}
              <div class="grid grid-cols-[64px_repeat(7,minmax(0,1fr))]">
                <div class="relative">
                  <For each={HOURS}>
                    {(hour) => (
                      <div
                        class="border-b border-edge/60 pr-2 pt-1 text-right text-xxs tabular-nums text-ink-muted"
                        style={{ height: `${HOUR_HEIGHT_PX}px` }}
                      >
                        {formatHourLabel(hour)}
                      </div>
                    )}
                  </For>
                </div>

                <For each={days()}>
                  {(day) => {
                    const isWeekend = day.getDay() === 0 || day.getDay() === 6;
                    const dayItems = () => timedForDay(day);
                    return (
                      <div
                        class={cn(
                          'relative border-l border-edge',
                          isWeekend && 'bg-surface-muted/35'
                        )}
                        style={{
                          height: `${HOURS.length * HOUR_HEIGHT_PX}px`,
                        }}
                      >
                        <For each={HOURS}>
                          {() => (
                            <div
                              class="border-b border-edge/60"
                              style={{ height: `${HOUR_HEIGHT_PX}px` }}
                            />
                          )}
                        </For>

                        <For each={dayItems()}>
                          {({ occ, pos }) => {
                            const label = occ.isBusyOnly
                              ? t('calendar.shareBusyBlock')
                              : (occ.title ?? t('calendar.shareBusyBlock'));
                            return (
                              <div
                                data-public-occurrence=""
                                class={cn(
                                  'absolute inset-x-1 overflow-hidden rounded-md border px-2 py-1 text-xs shadow-2xs',
                                  occ.isBusyOnly
                                    ? 'border-edge bg-surface-muted text-ink-muted'
                                    : 'border-accent/40 bg-accent/15 text-ink'
                                )}
                                style={{
                                  top: `${pos.top}px`,
                                  height: `${pos.height}px`,
                                }}
                              >
                                <div class="truncate font-medium leading-tight">
                                  {label}
                                </div>
                                <div class="truncate text-xxs opacity-80 tabular-nums">
                                  {formatTimeRange(pos.start, pos.end)}
                                </div>
                              </div>
                            );
                          }}
                        </For>
                      </div>
                    );
                  }}
                </For>
              </div>
            </div>
          </div>
        </Show>
      </main>
    </div>
  );
}
