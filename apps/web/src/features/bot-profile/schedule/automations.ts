import type { BlockReason } from '@app/features/routines/core/block-reasons';
import type { RoutineEventName } from '@app/features/routines/core/routine-triggers';
import {
  type Cron,
  firingsBetween,
  firingsOn,
  firingsPerDay,
  parseCron,
} from './cron';
import { type Day, dayBounds, dayOf, daysFrom } from './days';

export type AutomationTrigger =
  | { kind: 'schedule'; cron: string; timeZone: string }
  | { kind: 'once'; at: string }
  | {
      kind: 'event';
      events: readonly RoutineEventName[];
      /** The items it watches; every one when absent. */
      ids?: readonly string[];
      /** The inboxes it watches; every one when absent. */
      inboxes?: readonly string[];
    };

export type AutomationPriority = 'normal' | 'important';

/** One of a bot's automations, as its schedule and spend show it. */
export type Automation = {
  id: string;
  name: string;
  createdAt: string;
  /** What its owner chose; something else may still hold it. */
  enabled: boolean;
  /** A one-off that has run. */
  finished: boolean;
  priority: AutomationPriority;
  /** What keeps it from running while it is on. */
  blockReasons: readonly BlockReason[];
  triggers: readonly AutomationTrigger[];
};

/** An automation of another of the owner's bots. */
export type OtherAutomation = {
  id: string;
  name: string;
  botName: string;
  enabled: boolean;
  triggers: readonly AutomationTrigger[];
};

export type BotAutomations = {
  own: Automation[];
  others: OtherAutomation[];
};

/** What an automation's latest completed runs cost, in micro-dollars. */
export type RunCosts = {
  samples: number;
  medianMicros: number;
  lowestMicros: number;
  highestMicros: number;
};

/** What a run will likely cost, going by other automations. */
export type CostGuess = {
  micros: number;
  /** How many automations it goes by. */
  basis: number;
};

/** How many automations a guess goes by at most. */
const MOST_COMPARED = 10;

/**
 * The automations to compare a new one with: those started the same way, by
 * the clock or by an event, or all when there are none such.
 */
export function comparable<T extends { triggers: Automation['triggers'] }>(
  triggers: Automation['triggers'],
  others: readonly T[]
): T[] {
  const waits = (all: Automation['triggers']) =>
    all.some(({ kind }) => kind === 'event');
  const alike = others.filter(
    (other) => waits(other.triggers) === waits(triggers)
  );
  return (alike.length > 0 ? alike : others).slice(0, MOST_COMPARED);
}

/** The middle of what the usual run of each cost; undefined when none ran. */
export function guessCost(
  costs: readonly (RunCosts | null | undefined)[]
): CostGuess | undefined {
  const usual = costs
    .flatMap((one) => (one ? [one.medianMicros] : []))
    .sort((a, b) => a - b);
  const upper = usual[Math.floor(usual.length / 2)];
  const lower = usual[Math.floor((usual.length - 1) / 2)];
  if (upper === undefined || lower === undefined) return undefined;
  return { micros: Math.round((lower + upper) / 2), basis: usual.length };
}

/** A time an event set an automation off. */
export type EventFiring = {
  at: number;
  /** Its condition said no, so nothing ran. */
  skipped: boolean;
};

export type AutomationRuns = {
  /** By automation; null for one without a completed run. */
  costs: Record<string, RunCosts | null>;
  /** By automation; only ones that wait for an event. */
  firings: Record<string, EventFiring[]>;
};

export const LANES = ['schedule', 'once', 'event'] as const;
export type Lane = (typeof LANES)[number];

/** On, and with something left to run. */
export function isActive(automation: Automation): boolean {
  return automation.enabled && !automation.finished;
}

/** Whether it is on and yet doesn't run. */
export function isHeld(automation: Automation): boolean {
  return isActive(automation) && automation.blockReasons.length > 0;
}

const DAY_MS = 86_400_000;

/** More firings a day than this are one band instead of a mark each. */
const MOST_MARKS = 24;

/** An automation's runs in one lane on one day. */
export type DayRuns = {
  count: number;
  /** Each run; empty when there are too many to tell apart. */
  times: number[];
  /** When the first and the last one is. */
  from: number;
  to: number;
};

function runsOf(times: number[], count = times.length): DayRuns | undefined {
  const [first] = times;
  const last = times.at(-1);
  if (first === undefined || last === undefined) return undefined;
  return {
    count,
    times: count > MOST_MARKS ? [] : times,
    from: first,
    to: last,
  };
}

/** The first and the last firing of one that fires all day long. */
function edges(cron: Cron, zone: string, from: number, to: number): number[] {
  const ends = <T>(all: readonly T[]) => [all[0], all.at(-1)] as T[];
  const times = firingsBetween(
    {
      ...cron,
      hours: ends(cron.hours),
      minutes: ends(cron.minutes),
      seconds: ends(cron.seconds),
    },
    zone,
    from,
    to
  );
  return times;
}

/**
 * When `automation` runs on `day` of `zone` in one lane: planned times for
 * schedules and one-offs, the runs events started for the rest. Undefined on
 * a day it doesn't run.
 */
export function runsOn(
  automation: Automation,
  lane: Lane,
  day: Day,
  zone: string,
  firings: readonly EventFiring[] = []
): DayRuns | undefined {
  const { from, to } = dayBounds(day, zone);
  const within = (at: number) => at >= from && at < to;
  if (lane === 'event')
    return runsOf(
      firings
        .filter((firing) => !firing.skipped && within(firing.at))
        .map((firing) => firing.at)
        .sort((a, b) => a - b)
    );

  // It could not run before it was there.
  const since = Math.max(from, Date.parse(automation.createdAt));
  let count = 0;
  const times: number[] = [];
  for (const trigger of automation.triggers) {
    if (trigger.kind !== lane) continue;
    if (trigger.kind === 'once') {
      const at = Date.parse(trigger.at);
      if (!within(at)) continue;
      times.push(at);
      count += 1;
    }
    if (trigger.kind === 'schedule') {
      const cron = parseCron(trigger.cron);
      if (!cron || since >= to) continue;
      const often = firingsPerDay(cron) > MOST_MARKS;
      const found = often
        ? edges(cron, trigger.timeZone, since, to)
        : firingsBetween(cron, trigger.timeZone, since, to);
      times.push(...found);
      count += often && found.length > 0 ? firingsPerDay(cron) : found.length;
    }
  }
  return runsOf(
    times.sort((a, b) => a - b),
    count
  );
}

/**
 * The automations of one lane while `days` are shown, by when they first run
 * then; those that don't come last. A one-off that has run shows only among
 * the days it ran on.
 */
export function laneOf(
  automations: readonly Automation[],
  lane: Lane,
  days: readonly Day[],
  zone: string
): Automation[] {
  const first = (automation: Automation) => {
    const starts = days.flatMap(
      (day) => runsOn(automation, lane, day, zone)?.from ?? []
    );
    return starts[0] ?? Number.POSITIVE_INFINITY;
  };
  return automations
    .filter(({ triggers }) => triggers.some(({ kind }) => kind === lane))
    .map((automation) => ({ automation, at: first(automation) }))
    .filter(({ automation, at }) => !automation.finished || Number.isFinite(at))
    .sort((a, b) => {
      if (a.at !== b.at) return a.at < b.at ? -1 : 1;
      return a.automation.name.localeCompare(b.automation.name);
    })
    .map(({ automation }) => automation);
}

/** What events did in the 24 hours before `now`. */
export function lastDay(
  firings: readonly EventFiring[],
  now: number
): { ran: number; skipped: number } {
  const recent = firings.filter(({ at }) => at > now - DAY_MS && at <= now);
  const skipped = recent.filter((firing) => firing.skipped).length;
  return { ran: recent.length - skipped, skipped };
}

/** How many days a month of forecast is. */
const MONTH_DAYS = 30;

export type Forecast = {
  dayMicros: number;
  monthMicros: number;
  /** How many of the counted automations have no run to tell their cost by. */
  unknown: number;
};

/** How often `automation` runs on each of `days`, waiting for events at the
 *  pace of the last 24 hours. */
function runsAcross(
  automation: Automation,
  days: readonly Day[],
  zone: string,
  eventsADay: number
): number {
  let runs = 0;
  for (const trigger of automation.triggers) {
    if (trigger.kind === 'event') continue;
    if (trigger.kind === 'once') {
      if (days.includes(dayOf(Date.parse(trigger.at), zone))) runs += 1;
      continue;
    }
    const cron = parseCron(trigger.cron);
    if (cron) for (const day of days) runs += firingsOn(cron, day);
  }
  const waits = automation.triggers.some(({ kind }) => kind === 'event');
  return waits ? runs + eventsADay * days.length : runs;
}

/**
 * What the schedule will likely spend on `day` and in the 30 days from `now`:
 * for each automation that is on, its runs times what its middle run cost.
 */
export function forecast(
  automations: readonly Automation[],
  runs: AutomationRuns,
  { day, zone, now }: { day: Day; zone: string; now: number }
): Forecast {
  const month = daysFrom(dayOf(now, zone), MONTH_DAYS);
  const total: Forecast = { dayMicros: 0, monthMicros: 0, unknown: 0 };

  for (const automation of automations.filter(isActive)) {
    const eventsADay = lastDay(runs.firings[automation.id] ?? [], now).ran;
    const median = runs.costs[automation.id]?.medianMicros;
    if (median === undefined) {
      total.unknown += 1;
      continue;
    }
    total.dayMicros += median * runsAcross(automation, [day], zone, eventsADay);
    total.monthMicros +=
      median * runsAcross(automation, month, zone, eventsADay);
  }
  return total;
}

/** Two lists of what is watched have something in common; watching everything
 *  shares with any list. */
function meets(a?: readonly string[], b?: readonly string[]): boolean {
  if (!a || !b) return true;
  return a.some((one) => b.includes(one));
}

export type Overlap = {
  automation: Automation;
  other: OtherAutomation;
  event: RoutineEventName;
};

/** Automations of this bot that wait for the same event as another bot's: both
 *  run each time it happens. */
export function overlaps({ own, others }: BotAutomations): Overlap[] {
  const found: Overlap[] = [];
  for (const automation of own.filter(isActive))
    for (const other of others.filter(({ enabled }) => enabled)) {
      const event = sharedEvent(automation.triggers, other.triggers);
      if (event) found.push({ automation, other, event });
    }
  return found;
}

function sharedEvent(
  mine: readonly AutomationTrigger[],
  theirs: readonly AutomationTrigger[]
): RoutineEventName | undefined {
  for (const a of mine)
    for (const b of theirs) {
      if (a.kind !== 'event' || b.kind !== 'event') continue;
      const event = a.events.find((name) => b.events.includes(name));
      if (event && meets(a.ids, b.ids) && meets(a.inboxes, b.inboxes))
        return event;
    }
  return undefined;
}
