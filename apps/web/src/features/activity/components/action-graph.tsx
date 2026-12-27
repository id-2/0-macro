import { formatLocale, interfaceLanguage, t } from '@app/lib/i18n';
import { createElementSize } from '@solid-primitives/resize-observer';
import { cn, Layer, Skeleton, Tooltip } from '@ui';
import {
  createEffect,
  createMemo,
  createSignal,
  createUniqueId,
  For,
  Show,
} from 'solid-js';
import { match } from 'ts-pattern';
import { parseOverviewDate } from '../core/activity-dates';
import {
  type ActivityStats,
  formatDayLabel,
  formatMonthName,
  formatStreak,
  summarizeActivity,
} from '../core/activity-stats';
import {
  buildContributionGrid,
  type ContributionDay,
  type ContributionWeek,
  type HeatmapGeometry,
  heatmapGeometry,
  scrollLeftAtWeeksFromEnd,
  weeksFromEnd,
} from '../core/contribution-grid';
import { dayLabel, periodLabel, stepDay } from '../core/day-label';
import type { ActivityOverview } from '../core/event';
import type { ActivityIntensity } from '../core/intensity';
import { ActionDaysList, DayReadout } from './action-days';

function weekdayLabels(): string[] {
  return [
    '',
    t('activity.weekdayMon'),
    '',
    t('activity.weekdayWed'),
    '',
    t('activity.weekdayFri'),
    '',
  ];
}

function actionLabel(day: ContributionDay): string {
  return t('activity.actionsOnDate', {
    count: day.count,
    date: dayLabel(day.date),
  });
}

function localizedMonthLetter(
  week: ContributionWeek,
  fallback: string
): string {
  if (interfaceLanguage() === 'en') return fallback.slice(0, 1);
  const firstVisible = week.find((day): day is ContributionDay => day !== null);
  const firstOfMonth = week.find(
    (day): day is ContributionDay => day !== null && day.date.endsWith('-01')
  );
  const target = firstOfMonth ?? firstVisible;
  if (!target) return fallback.slice(0, 1);
  const shortMonth = new Intl.DateTimeFormat(formatLocale(), {
    timeZone: 'UTC',
    month: 'short',
  }).format(parseOverviewDate(target.date));
  return shortMonth.slice(0, 1).toUpperCase();
}

function monthStat(yearMonth: string | null): string {
  if (!yearMonth) return '—';
  if (interfaceLanguage() === 'en') return formatMonthName(yearMonth);
  const formatted = new Intl.DateTimeFormat(formatLocale(), {
    timeZone: 'UTC',
    month: 'long',
  }).format(parseOverviewDate(`${yearMonth}-01`));
  return formatted.length > 0
    ? formatted[0].toUpperCase() + formatted.slice(1)
    : formatted;
}

function dayStat(date: string | null): string {
  if (!date) return '—';
  if (interfaceLanguage() === 'en') return formatDayLabel(date);
  return new Intl.DateTimeFormat(formatLocale(), {
    timeZone: 'UTC',
    month: 'short',
    day: 'numeric',
    year: 'numeric',
  }).format(parseOverviewDate(date));
}

function streakStat(days: number): string {
  if (interfaceLanguage() === 'en') return formatStreak(days);
  return t('activity.streakDays', { count: days });
}

/**
 * The actions heatmap as a side-panel-style card: a titled header row, the
 * year of day cells, and a compact stats row, divided like `SidePanel.Card`
 * so it reads as list chrome rather than a dashboard tile.
 *
 * With `skeleton`, the same layout renders shimmer placeholders in place of
 * the numbers and day cells. Pass a `placeholderOverview` so the geometry
 * matches the card that replaces it.
 *
 * The whole year is always on the board and spans the card: in a wide pane
 * the leftover width opens the seams between weeks, cells shrink with the
 * pane down to `HEATMAP_MIN_CELL`, and below that the week area scrolls
 * sideways, opened on the newest week. The geometry comes from measuring
 * the week area.
 *
 * No value needs a hover: a click, a tap or the arrow keys pick a day and the
 * line under the board says its count, and the list below it has every day.
 */
export function ActionGraph(props: {
  overview: ActivityOverview;
  skeleton?: boolean;
}) {
  const [weekArea, setWeekArea] = createSignal<HTMLDivElement>();
  const weekAreaSize = createElementSize(weekArea);
  const grid = createMemo(() => buildContributionGrid(props.overview));
  const geometry = createMemo(() =>
    heatmapGeometry(weekAreaSize.width, grid().weeks.length)
  );
  const monthLabels = createMemo(
    () =>
      new Map(
        grid().monthLabels.map(({ label, weekIndex }) => [
          weekIndex,
          localizedMonthLetter(grid().weeks[weekIndex] ?? [], label),
        ])
      )
  );
  const stats = createMemo(() => summarizeActivity(props.overview));
  const skeleton = () => props.skeleton === true;
  const days = createMemo(() =>
    grid()
      .weeks.flat()
      .filter((day): day is ContributionDay => day !== null)
  );
  const [picked, setPicked] = createSignal<string>();
  // The newest day until one is picked, and again once a picked day has
  // left the period.
  const current = createMemo(() => {
    const date = picked();
    return days().find((day) => day.date === date) ?? days().at(-1);
  });
  const readoutId = createUniqueId();

  const card = () => (
    <section
      class="overflow-hidden rounded-lg border border-edge-muted bg-surface"
      aria-labelledby="activity-actions-heading"
      data-activity-graph-skeleton={skeleton() || undefined}
    >
      <div class="divide-y divide-edge-muted text-xs">
        <ActionGraphHeader
          total={props.overview.total}
          period={periodLabel(props.overview)}
          skeleton={skeleton()}
        />
        <ContributionHeatmap
          weeks={grid().weeks}
          monthLabels={monthLabels()}
          geometry={geometry()}
          skeleton={skeleton()}
          weekAreaRef={setWeekArea}
          selected={current()?.date}
          readoutId={readoutId}
          onSelect={setPicked}
          onStep={(offset) => {
            const next = stepDay(days(), current()?.date, offset);
            if (next) setPicked(next);
          }}
        />
        <Show when={!skeleton()}>
          <DayReadout id={readoutId} day={current()} />
        </Show>
        <ActionGraphStats stats={stats()} skeleton={skeleton()} />
        <Show when={!skeleton()}>
          <ActionDaysList days={days()} />
        </Show>
      </div>
    </section>
  );

  return (
    <Layer depth={2}>
      <Show when={skeleton()} fallback={card()}>
        <Skeleton.Root label={t('activity.loadingOverview')}>
          {card()}
        </Skeleton.Root>
      </Show>
    </Layer>
  );
}

function SkeletonText(props: { width: number }) {
  return (
    <Skeleton.Line
      size="xs"
      width={props.width}
      class="inline-flex align-middle"
    />
  );
}

function ActionGraphHeader(props: {
  total: number;
  period: string;
  skeleton: boolean;
}) {
  return (
    <header class="flex min-h-7 flex-wrap items-center gap-x-3 gap-y-1 px-4 py-2">
      <h2
        id="activity-actions-heading"
        class="font-semibold text-ink-muted text-xs"
      >
        {t('activity.actions')}{' '}
        <Show when={!props.skeleton} fallback={<SkeletonText width={32} />}>
          <span class="text-ink-extra-muted tabular-nums">
            ({props.total.toLocaleString(formatLocale())})
          </span>
        </Show>
      </h2>
      <Show when={!props.skeleton}>
        <span class="text-ink-extra-muted" data-activity-period>
          {props.period}
        </span>
      </Show>
      <IntensityLegend />
    </header>
  );
}

function IntensityLegend() {
  return (
    <div class="ml-auto flex shrink-0 items-center gap-1 text-ink-extra-muted">
      <span>{t('activity.fewer')}</span>
      <For each={[0, 1, 2, 3, 4] as const}>
        {(level) => (
          <IntensitySwatch level={level} class="size-2.5 rounded-[3px]" />
        )}
      </For>
      <span>{t('activity.more')}</span>
    </div>
  );
}

/**
 * Month letters ride inside each week column so they scroll with the weeks.
 * The week area is measured for the geometry and, when the year still does
 * not fit at the smallest cell, scrolls sideways from the newest week.
 */
function ContributionHeatmap(props: {
  weeks: ContributionWeek[];
  monthLabels: Map<number, string>;
  geometry: HeatmapGeometry;
  skeleton: boolean;
  weekAreaRef: (element: HTMLDivElement) => void;
  selected?: string;
  readoutId: string;
  onSelect: (date: string) => void;
  /** Move the picked day by this many days. */
  onStep: (offset: number) => void;
}) {
  let weekArea: HTMLDivElement | undefined;
  // Where the user has panned to, in weeks from the newest week; undefined
  // until the area first overflows. Kept in weeks so a resize that changes
  // the cell size restores the same weeks rather than the same pixels.
  let panned: number | undefined;

  // Weeks are columns, so left and right move by a week.
  const onKeyDown = (event: KeyboardEvent) => {
    const offset = match(event.key)
      .with('ArrowLeft', () => -7)
      .with('ArrowRight', () => 7)
      .with('ArrowUp', () => -1)
      .with('ArrowDown', () => 1)
      .otherwise(() => undefined);
    if (offset === undefined) return;
    event.preventDefault();
    props.onStep(offset);
    weekArea
      ?.querySelector(`[data-activity-date="${props.selected}"]`)
      ?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
  };

  const onClick = (event: MouseEvent) => {
    if (!(event.target instanceof Element)) return;
    const date = event.target
      .closest('[data-activity-date]')
      ?.getAttribute('data-activity-date');
    if (date) props.onSelect(date);
  };

  const rememberPan = () => {
    if (weekArea && props.geometry.overflows) {
      panned = weeksFromEnd(weekArea, props.geometry);
    }
  };

  // Runs after the style bindings below have applied the new variables, so
  // the scroll extents it reads are already the new geometry's.
  createEffect(() => {
    const geometry = props.geometry;
    if (!weekArea) return;
    if (!geometry.overflows) {
      panned = undefined;
      return;
    }
    // Entering overflow opens on the newest week; later geometry changes
    // (a pane drag, a rotation) keep the weeks the user was looking at.
    panned ??= 0;
    weekArea.scrollLeft = scrollLeftAtWeeksFromEnd(panned, weekArea, geometry);
  });

  return (
    <div
      class="flex items-stretch px-4 py-3"
      // In px rather than rem so the fit holds when Dynamic Type scales the
      // root font size.
      style={{
        '--heatmap-cell': `${props.geometry.cell}px`,
        '--heatmap-gap': `${props.geometry.gap}px`,
        '--heatmap-column-gap': `${props.geometry.columnGap}px`,
      }}
      data-activity-heatmap
    >
      <WeekdayGutter />
      <div
        ref={(element) => {
          weekArea = element;
          props.weekAreaRef(element);
        }}
        class="min-w-0 flex-1 overflow-x-auto overflow-y-hidden overscroll-x-contain rounded-sm [scrollbar-width:none] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/40 [&::-webkit-scrollbar]:hidden"
        role="group"
        tabIndex={props.skeleton ? undefined : 0}
        aria-label={t('activity.calendarLabel')}
        aria-describedby={props.skeleton ? undefined : props.readoutId}
        onScroll={rememberPan}
        onKeyDown={onKeyDown}
        onClick={onClick}
        data-activity-heatmap-weeks
      >
        <div class="flex w-max gap-(--heatmap-column-gap)">
          <For each={props.weeks}>
            {(week, index) => (
              <HeatmapWeek
                week={week}
                monthLabel={props.monthLabels.get(index())}
                skeleton={props.skeleton}
                selected={props.selected}
              />
            )}
          </For>
        </div>
      </div>
    </div>
  );
}

function WeekdayGutter() {
  return (
    <div class="mr-1.5 flex w-3.5 shrink-0 flex-col gap-(--heatmap-gap) text-ink-extra-muted text-xs">
      <span aria-hidden class="mb-1 h-3 shrink-0" />
      <For each={weekdayLabels()}>
        {(label) => (
          <span class="flex h-(--heatmap-cell) items-center leading-none">
            {label}
          </span>
        )}
      </For>
    </div>
  );
}

function HeatmapWeek(props: {
  week: ContributionWeek;
  monthLabel?: string;
  skeleton: boolean;
  selected?: string;
}) {
  return (
    <div class="flex w-(--heatmap-cell) shrink-0 flex-col gap-(--heatmap-gap)">
      <span class="mb-1 h-3 shrink-0 overflow-visible text-center text-ink-extra-muted text-xs leading-none">
        {props.monthLabel}
      </span>
      <For each={props.week}>
        {(day) => (
          <DaySquare
            day={day}
            skeleton={props.skeleton}
            selected={day !== null && day.date === props.selected}
          />
        )}
      </For>
    </div>
  );
}

function DaySquare(props: {
  day: ContributionDay | null;
  skeleton: boolean;
  selected: boolean;
}) {
  const day = props.day;
  if (!day) {
    return <span class="size-(--heatmap-cell) shrink-0" />;
  }

  const label = actionLabel(day);
  return (
    <Show
      when={!props.skeleton}
      fallback={
        <Skeleton.Box radius="sm" class="size-(--heatmap-cell) rounded-[3px]" />
      }
    >
      <Tooltip
        as="span"
        placement="top"
        class="block size-(--heatmap-cell) shrink-0"
        label={label}
      >
        <IntensitySwatch
          level={day.intensity}
          class={cn(
            'block size-full rounded-[3px]',
            props.selected &&
              'ring-1 ring-ink ring-offset-1 ring-offset-surface'
          )}
          aria-label={label}
          data-activity-day
          data-activity-date={day.date}
        />
      </Tooltip>
    </Show>
  );
}

function IntensitySwatch(props: {
  level: ActivityIntensity;
  class?: string;
  'aria-label'?: string;
  'data-activity-day'?: boolean;
  'data-activity-date'?: string;
}) {
  return (
    <span
      aria-label={props['aria-label']}
      data-activity-day={props['data-activity-day'] || undefined}
      data-activity-date={props['data-activity-date']}
      class={cn(
        match(props.level)
          .with(0, () => 'bg-ink/10')
          .with(1, () => 'bg-accent/25')
          .with(2, () => 'bg-accent/45')
          .with(3, () => 'bg-accent/70')
          .with(4, () => 'bg-accent')
          .exhaustive(),
        props.class
      )}
    />
  );
}

function ActionGraphStats(props: { stats: ActivityStats; skeleton: boolean }) {
  return (
    <dl class="flex flex-wrap items-center gap-x-4 gap-y-1 px-4 py-2 @max-2xl/u-list:grid @max-2xl/u-list:grid-cols-2 @max-md/u-list:gap-y-2">
      <Stat
        label={t('activity.mostActiveMonth')}
        value={monthStat(props.stats.mostActiveMonth)}
        skeleton={props.skeleton}
      />
      <Stat
        label={t('activity.mostActiveDay')}
        value={dayStat(props.stats.mostActiveDay)}
        skeleton={props.skeleton}
      />
      <Stat
        label={t('activity.longestStreak')}
        value={streakStat(props.stats.longestStreak)}
        skeleton={props.skeleton}
      />
      <Stat
        label={t('activity.currentStreak')}
        value={streakStat(props.stats.currentStreak)}
        skeleton={props.skeleton}
      />
    </dl>
  );
}

function Stat(props: { label: string; value: string; skeleton: boolean }) {
  return (
    <div class="flex min-w-0 items-center gap-1.5 @max-md/u-list:flex-col @max-md/u-list:items-start @max-md/u-list:gap-0">
      <dt class="shrink-0 text-ink-extra-muted">{props.label}</dt>
      <dd class="min-w-0 max-w-full truncate font-medium text-ink tabular-nums">
        <Show when={!props.skeleton} fallback={<SkeletonText width={48} />}>
          {props.value}
        </Show>
      </dd>
    </div>
  );
}
