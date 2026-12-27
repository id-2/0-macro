import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { throwOnErr } from '@core/util/result';
import type { OwnerRequestContext } from './client';

/** What everyone's bots spent on their own over some time. */
export type BotsSpend = {
  usd: number;
  calls: number;
  /** Calls whose price isn't known, so they are missing from `usd`. */
  unpriced: number;
};

/** The admin usage summary, as far as the bots' total reads it. */
type UsageSummary = {
  total: number;
  entries: { entries: { cost: { price?: { total: number } | null } }[] }[];
};

/** Reads only bots' background work: the chat with a bot is in the chat's own
 *  spend. */
export async function fetchBotsSpend(
  ctx: OwnerRequestContext,
  window: { from: string; until: string }
): Promise<BotsSpend> {
  const summary = await throwOnErr(() =>
    fetchWithToken<UsageSummary>(
      `${SERVER_HOSTS['cognition-service']}/ai-cost/usage`,
      {
        method: 'POST',
        body: JSON.stringify({ ...window, features: ['bot_background'] }),
        signal: ctx.signal,
      }
    )
  );
  const calls = summary.entries.flatMap(({ entries }) => entries);
  return {
    usd: summary.total,
    calls: calls.length,
    unpriced: calls.filter(({ cost }) => !cost.price).length,
  };
}
