import { invalidateSchedules } from '@app/features/routines/queries/schedules';
import { queryClient } from '@queries/client';
import type { BotLimit } from '@service-scheduled-action/generated/schemas/botLimit';
import { queryOptions, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import type { Read, SpendSource } from '../context/bot-profile-context';
import type { SpendLimit, SpendReport } from '../spend/spend';
import { outcomeOf, read, readOf, send } from './http';
import { botProfileKeys } from './keys';

/** Spend is added as runs go on. */
const SPEND_POLL_MS = 30_000;

function limitQueryOptions() {
  return queryOptions({
    queryKey: botProfileKeys.limit.queryKey,
    queryFn: ({ signal }) =>
      read<BotLimit>(
        'scheduled-action',
        '/scheduled-actions/bot-limit',
        signal
      ),
    refetchOnMount: 'always',
    refetchInterval: SPEND_POLL_MS,
  });
}

function reportQueryOptions(botId: string, days: number) {
  return queryOptions({
    queryKey: botProfileKeys.spend(botId, days).queryKey,
    queryFn: ({ signal }) =>
      read<SpendReport>(
        'cognition-service',
        `/bot-spend/${botId}?${new URLSearchParams({ days: String(days) })}`,
        signal
      ),
    refetchOnMount: 'always',
    refetchInterval: SPEND_POLL_MS,
  });
}

function toSpendLimit(limit: BotLimit, botId: string): SpendLimit {
  const bot = limit.bots.find((one) => one.botId === botId);
  return {
    limitMicros: limit.limitMicros,
    spentMicros: limit.spentMicros,
    remainingMicros: limit.remainingMicros,
    level: limit.level,
    resetsAt: limit.resetsAt,
    defaultRunCapMicros: limit.defaultRunCapMicros,
    bot: {
      spentMicros: bot?.spentMicros ?? 0,
      caps: {
        dailyMicros: bot?.dailyCapMicros ?? undefined,
        runMicros: bot?.runCapMicros ?? undefined,
      },
    },
  };
}

/** The owner's daily limit, with the bot's own caps. */
export function useBotSpendLimit(botId: Accessor<string>): Read<SpendLimit> {
  const limit = useQuery(limitQueryOptions);
  return readOf(limit, (all) => toSpendLimit(all, botId()));
}

export function useSpendSource(
  botId: Accessor<string>,
  days: Accessor<number>
): SpendSource {
  const limit = useBotSpendLimit(botId);
  const report = useQuery(() => reportQueryOptions(botId(), days()));

  return {
    limit,
    report: readOf(report, (all) => all),
    saveCaps: async ({ dailyMicros, runMicros }) => {
      const saved = await send<BotLimit>(
        'scheduled-action',
        'PUT',
        `/scheduled-actions/bot-limit/bots/${botId()}`,
        // Null takes a cap away; a field left out would keep it.
        {
          dailyCapMicros: dailyMicros ?? null,
          runCapMicros: runMicros ?? null,
        }
      );
      if (saved.ok)
        queryClient.setQueryData(limitQueryOptions().queryKey, saved.data);
      // A cap stops and resumes the bot's automations at once.
      await invalidateSchedules();
      return outcomeOf(saved);
    },
  };
}
