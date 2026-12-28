import { fireAndForget } from '@core/util/fireAndForget';
import { type Accessor, createEffect, on } from 'solid-js';
import { type BriefState, briefDay, isBriefDue } from '../core/schedule';

/** How long to leave the server alone after it could not take a claim. */
const RETRY_MS = 5 * 60_000;

/**
 * Asks for the day once the brief is due and the moment suits. The server
 * grants a day to one tab of one device, which alone may open the brief by
 * itself then.
 */
export function createDayClaim(options: {
  state: Accessor<BriefState | undefined>;
  now: Accessor<Date>;
  suits: (now: Date) => boolean;
  claim: (day: string) => Promise<boolean>;
  /** Runs at a moment that suits, which may be later than the grant. */
  onGranted?: () => void;
}): void {
  let claiming = false;
  let quietUntil = 0;
  let granted: string | undefined;

  const useGrant = (now: Date) => {
    if (granted === undefined) return;
    const isToday = granted === briefDay(now);
    if (isToday && !options.suits(now)) return;
    granted = undefined;
    if (isToday) options.onGranted?.();
  };

  const claimDay = async (now: Date) => {
    claiming = true;
    try {
      const day = briefDay(now);
      if (await options.claim(day)) granted = day;
    } catch (error) {
      quietUntil = now.getTime() + RETRY_MS;
      throw error;
    } finally {
      claiming = false;
    }
    // The person may have started typing while the server answered.
    useGrant(options.now());
  };

  createEffect(
    on([options.state, options.now], ([state, now]) => {
      useGrant(now);
      if (!state || claiming || now.getTime() < quietUntil) return;
      if (!isBriefDue(state, now) || !options.suits(now)) return;
      fireAndForget(claimDay(now), 'daily-brief');
    })
  );
}
