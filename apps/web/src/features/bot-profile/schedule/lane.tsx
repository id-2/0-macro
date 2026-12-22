import type { BlockReason } from '@app/features/routines/core/block-reasons';
import { t } from '@app/lib/i18n';
import { Key } from '@solid-primitives/keyed';
import { cn } from '@ui';
import { createMemo, For, Show } from 'solid-js';
import {
  type Automation,
  type AutomationRuns,
  type DayRuns,
  isHeld,
  type Lane,
  lastDay,
  runsOn,
} from './automations';
import { type Day, dayBounds, dayOf } from './days';
import { HeldNotice } from './held-notice';
import {
  clock,
  dayInShort,
  dayInWords,
  eventNames,
  timesInShort,
  timesInWords,
  weekdayInShort,
} from './words';

/** What the whole ribbon is drawn for. */
export type RibbonView = {
  /** One day, or the seven of a week. */
  days: readonly Day[];
  zone: string;
  now: number;
  /** Undefined until it is known. */
  runs?: AutomationRuns;
};

/** The hours named along a day's axis. */
const HOURS = [0, 3, 6, 9, 12, 15, 18, 21];

/** Where `at` is along `day`, in percent; undefined outside it. */
function place(at: number, day: Day, zone: string): number | undefined {
  const { from, to } = dayBounds(day, zone);
  if (at < from || at >= to) return undefined;
  return ((at - from) / (to - from)) * 100;
}

function NowLine(props: { view: RibbonView; day: Day }) {
  return (
    <Show when={place(props.view.now, props.day, props.view.zone)}>
      {(left) => (
        <span
          data-now
          class="absolute inset-y-0 w-0.5 -translate-x-1/2 bg-accent"
          style={{ left: `${left()}%` }}
        />
      )}
    </Show>
  );
}

/** Names the hours, or the days of a week, above the lanes. Only on a wide
 *  page: a narrow one lists the times. */
export function RibbonAxis(props: { view: RibbonView; today: Day }) {
  const single = () => props.view.days.length === 1;

  return (
    <div
      aria-hidden="true"
      class="hidden h-7 grid-cols-[12rem_1fr] items-center gap-3 text-xs tabular-nums text-ink-muted @[620px]:grid"
    >
      <span />
      <Show
        when={single()}
        fallback={
          <span class="grid grid-cols-7">
            <For each={props.view.days}>
              {(day) => (
                <span
                  class={cn(
                    'text-center',
                    day === props.today && 'font-medium text-ink'
                  )}
                >
                  {dayInShort(day, props.view.zone)}
                </span>
              )}
            </For>
          </span>
        }
      >
        <span class="relative h-4">
          <For each={HOURS}>
            {(hour) => (
              <span
                class={cn('absolute', hour > 0 && '-translate-x-1/2')}
                style={{ left: `${(hour / 24) * 100}%` }}
              >
                {String(hour).padStart(2, '0')}
              </span>
            )}
          </For>
        </span>
      </Show>
    </div>
  );
}

/** One automation's day along the hours. The times are written beside it. */
function DayTrack(props: { view: RibbonView; day: Day; runs?: DayRuns }) {
  const at = (instant: number) =>
    place(instant, props.day, props.view.zone) ?? 0;

  return (
    <div
      aria-hidden="true"
      class="relative hidden min-h-11 self-stretch @[620px]:block"
    >
      <For each={HOURS}>
        {(hour) => (
          <span
            class="absolute inset-y-0 w-px bg-edge-muted"
            style={{ left: `${(hour / 24) * 100}%` }}
          />
        )}
      </For>
      <Show when={props.runs}>
        {(runs) => (
          <Show
            when={runs().times.length > 0}
            fallback={
              <span
                class="absolute top-1/2 h-3 -translate-y-1/2 rounded-full bg-ink/40"
                style={{
                  left: `${at(runs().from)}%`,
                  right: `${100 - at(runs().to)}%`,
                }}
              />
            }
          >
            <For each={runs().times}>
              {(time) => (
                <span
                  class="absolute top-1/2 size-3 -translate-1/2 rounded-full bg-ink ring-2 ring-surface"
                  style={{ left: `${at(time)}%` }}
                />
              )}
            </For>
          </Show>
        )}
      </Show>
      <NowLine view={props.view} day={props.day} />
    </div>
  );
}

function AutomationRow(props: {
  automation: Automation;
  lane: Lane;
  view: RibbonView;
  fixing: boolean;
  onOpen(): void;
  onFix(reason: BlockReason): void;
}) {
  const zone = () => props.view.zone;
  const firings = () => props.view.runs?.firings[props.automation.id];
  const days = createMemo(() =>
    props.view.days.map((day) => ({
      day,
      runs: runsOn(props.automation, props.lane, day, zone(), firings()),
    }))
  );
  const single = () => (days().length === 1 ? days()[0] : undefined);
  const state = () => {
    if (props.automation.finished) return t('botSchedule.done');
    return props.automation.enabled ? undefined : t('botSchedule.off');
  };

  const onDay = (day: Day, runs: DayRuns) =>
    `${weekdayInShort(day, zone())} ${timesInShort(runs, zone())}`;

  /** When a one-off is due that isn't among the days shown. */
  const elsewhere = () => {
    for (const trigger of props.automation.triggers) {
      if (trigger.kind !== 'once' || props.lane !== 'once') continue;
      const day = dayOf(Date.parse(trigger.at), zone());
      return `${dayInWords(day, zone())}, ${clock(Date.parse(trigger.at), zone())}`;
    }
    return undefined;
  };

  const times = () => {
    const one = single();
    if (one)
      return one.runs
        ? timesInWords(one.runs, zone())
        : (elsewhere() ?? t('botSchedule.notThisDay'));

    const each = days().flatMap(({ day, runs }) =>
      runs ? [onDay(day, runs)] : []
    );
    if (each.length > 0) return each.join(' · ');
    return elsewhere() ?? t('botSchedule.notThisWeek');
  };
  /** What events did lately, whichever day is shown. */
  const recent = () => {
    const known = firings();
    if (!known) return t('botSchedule.lastDayUnknown');
    const { ran, skipped } = lastDay(known, props.view.now);
    return [
      t('botSchedule.lastDay', { count: ran }),
      skipped > 0
        ? t('botSchedule.lastDaySkipped', { count: skipped })
        : undefined,
    ]
      .filter(Boolean)
      .join(' · ');
  };

  return (
    <li class="grid min-w-0 gap-2 py-1.5" data-automation={props.automation.id}>
      <div class="grid min-w-0 gap-x-3 @[620px]:grid-cols-[12rem_1fr]">
        <button
          type="button"
          class="grid min-h-11 min-w-0 content-center gap-0.5 rounded-lg px-2 py-1 text-left outline-none focus-visible:outline-2 focus-visible:outline-accent not-touch:hover:bg-hover"
          onClick={() => props.onOpen()}
        >
          <span class="flex min-w-0 items-baseline gap-2">
            <span
              class={cn(
                'min-w-0 truncate text-sm font-medium',
                state() ? 'text-ink-muted' : 'text-ink'
              )}
            >
              {props.automation.name}
            </span>
            <Show when={state()}>
              <span class="shrink-0 text-xs text-ink-muted">{state()}</span>
            </Show>
          </span>
          <Show
            when={props.lane === 'event'}
            fallback={
              <span
                class={cn(
                  'text-xs tabular-nums text-ink-muted',
                  // A week's days have their own columns on a wide page.
                  !single() && '@[620px]:hidden'
                )}
              >
                {times()}
              </span>
            }
          >
            <span class="text-xs text-ink-muted">
              {eventNames(props.automation.triggers)}
            </span>
            <span class="text-xs tabular-nums text-ink-muted">{recent()}</span>
          </Show>
        </button>
        <Show
          when={single()}
          fallback={
            <ol class="hidden min-w-0 grid-cols-7 self-stretch @[620px]:grid">
              <For each={days()}>
                {({ day, runs }) => (
                  <li
                    class={cn(
                      'grid min-h-11 min-w-0 place-content-center border-l border-edge-muted text-xs tabular-nums text-ink',
                      place(props.view.now, day, zone()) !== undefined &&
                        'bg-accent-bg'
                    )}
                  >
                    <Show when={runs}>
                      {(found) => (
                        <>
                          <span class="sr-only">{dayInShort(day, zone())}</span>
                          {timesInShort(found(), zone())}
                        </>
                      )}
                    </Show>
                  </li>
                )}
              </For>
            </ol>
          }
        >
          {(one) => (
            <DayTrack view={props.view} day={one().day} runs={one().runs} />
          )}
        </Show>
      </div>
      <Show when={isHeld(props.automation)}>
        <HeldNotice
          name={props.automation.name}
          reasons={props.automation.blockReasons}
          disabled={props.fixing}
          onFix={(reason) => props.onFix(reason)}
        />
      </Show>
    </li>
  );
}

/** One kind of automations, a row each. */
export function RibbonLane(props: {
  lane: Lane;
  automations: readonly Automation[];
  view: RibbonView;
  fixing: boolean;
  onOpen(automationId: string): void;
  onFix(automation: Automation, reason: BlockReason): void;
}) {
  const title = () => t(`botSchedule.lane_${props.lane}`);

  return (
    <section
      aria-label={title()}
      class="grid min-w-0 gap-1 border-t border-edge-muted py-3 first:border-t-0"
    >
      <h3 class="px-2 text-sm font-medium text-ink">{title()}</h3>
      <Show when={props.lane === 'event' && props.automations.length > 0}>
        <p class="px-2 text-xs text-ink-muted">
          {t('botSchedule.laneEventNote')}
        </p>
      </Show>
      <Show
        when={props.automations.length > 0}
        fallback={
          <p class="px-2 py-1 text-sm text-ink-muted">
            {t(`botSchedule.laneEmpty_${props.lane}`)}
          </p>
        }
      >
        <ul class="grid min-w-0">
          <Key each={props.automations} by="id">
            {(automation) => (
              <AutomationRow
                automation={automation()}
                lane={props.lane}
                view={props.view}
                fixing={props.fixing}
                onOpen={() => props.onOpen(automation().id)}
                onFix={(reason) => props.onFix(automation(), reason)}
              />
            )}
          </Key>
        </ul>
      </Show>
    </section>
  );
}
