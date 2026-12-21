import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { throwOnErr } from '@core/util/result';
import { emailClient } from '@service-email/client';
import type { BotLimit } from '@service-scheduled-action/generated/schemas/botLimit';
import type { BotsToday } from '../core/bot-limit';

async function ownersTimeZone(signal: AbortSignal): Promise<string> {
  const settings = await emailClient.getCalendarTimeZone(signal);
  const own = settings.isOk() ? settings.value.timeZone?.timeZone : undefined;
  return own ?? Intl.DateTimeFormat().resolvedOptions().timeZone ?? 'UTC';
}

export async function fetchBotsToday(signal: AbortSignal): Promise<BotsToday> {
  const [limit, timeZone] = await Promise.all([
    throwOnErr(() =>
      fetchWithToken<BotLimit>(
        `${SERVER_HOSTS['scheduled-action']}/scheduled-actions/bot-limit`,
        { method: 'GET', signal }
      )
    ),
    ownersTimeZone(signal),
  ]);
  return { ...limit, timeZone };
}
