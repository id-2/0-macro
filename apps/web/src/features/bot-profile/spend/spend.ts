import type { Automation } from '../schedule/automations';

/** Spend and tokens summed over some AI calls. */
export type SpendTotals = {
  calls: number;
  costMicros: number;
  inputTokens: number;
  outputTokens: number;
  cacheReadTokens: number;
  cacheWriteTokens: number;
};

/** What a bot spent over some days, today included. */
export type SpendReport = {
  days: { day: string; background: SpendTotals; conversation: SpendTotals }[];
  automations: { automationId: string; runs: number; spend: SpendTotals }[];
};

export const SPEND_PERIODS = [1, 7, 30] as const;
export type SpendPeriod = (typeof SPEND_PERIODS)[number];

/** What a bot may spend; undefined where its owner set nothing. */
export type BotCaps = { dailyMicros?: number; runMicros?: number };

/** Today's spend against the owner's limit and the bot's own cap. */
export type SpendLimit = {
  limitMicros: number;
  spentMicros: number;
  remainingMicros: number;
  /** `warned` stops ordinary automations, `spent` all of them. */
  level: 'open' | 'warned' | 'spent';
  resetsAt: string;
  defaultRunCapMicros: number;
  bot: { spentMicros: number; caps: BotCaps };
};

/** What the owner has to know about the limits before anything else. */
export type SpendState =
  /** More is spent than the limit now allows, as after it was lowered. */
  'over' | 'exhausted' | 'capReached' | 'warned' | 'normal';

export function spendState(limit: SpendLimit): SpendState {
  const { bot } = limit;
  if (limit.level === 'spent')
    return limit.spentMicros > limit.limitMicros ? 'over' : 'exhausted';
  if (
    bot.caps.dailyMicros !== undefined &&
    bot.spentMicros >= bot.caps.dailyMicros
  )
    return 'capReached';
  return limit.level === 'warned' ? 'warned' : 'normal';
}

/** The bot's automations that a limit stopped. */
export function stoppedByLimit(
  automations: readonly Automation[]
): Automation[] {
  return automations.filter(
    ({ enabled, finished, blockReasons }) =>
      enabled &&
      !finished &&
      (blockReasons.includes('daily_limit') || blockReasons.includes('bot_cap'))
  );
}

export type AutomationSpendRow = {
  id: string;
  /** Undefined once it was deleted. */
  automation?: Automation;
  runs: number;
  spend?: SpendTotals;
};

/** Every automation of the bot with what it spent, dearest first; ones that
 *  spent nothing come last, by name. */
export function spendRows(
  report: SpendReport,
  automations: readonly Automation[]
): AutomationSpendRow[] {
  const known = new Map(automations.map((one) => [one.id, one]));
  const spent = report.automations
    .toSorted((a, b) => b.spend.costMicros - a.spend.costMicros)
    .map(({ automationId, runs, spend }) => ({
      id: automationId,
      automation: known.get(automationId),
      runs,
      spend,
    }));
  const listed = new Set(spent.map((row) => row.id));
  const idle = automations
    .filter((one) => !listed.has(one.id) && !one.finished)
    .toSorted((a, b) => a.name.localeCompare(b.name))
    .map((automation) => ({ id: automation.id, automation, runs: 0 }));
  return [...spent, ...idle];
}

export function backgroundTotal(report: SpendReport): number {
  return report.days.reduce((sum, day) => sum + day.background.costMicros, 0);
}
