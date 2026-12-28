import { useCallContextOptional } from '@channel/Call/CallContext';
import {
  useTutorialCompleted,
  useUserId,
  useUserInfo,
} from '@core/context/user';
import { fireAndForget } from '@core/util/fireAndForget';
import { queryReadyGate } from '@queries/gate';
import { createMemo } from 'solid-js';
import { loadDailyBriefWindow, openDailyBrief } from './open-daily-brief';
import { createClock } from './primitives/clock';
import { createDayClaim } from './primitives/day-claim';
import { createInterruptionCheck } from './primitives/interruption';
import { claimBriefDay, useBriefStateQuery } from './queries/brief-settings';

/** Opens the brief by itself at the time the person set. Shows nothing. */
export function DailyBriefSchedule() {
  const userId = useUserId();
  const userInfo = useUserInfo();
  const tutorialCompleted = useTutorialCompleted();
  const forPerson = createMemo(
    () =>
      userId() !== undefined && !!tutorialCompleted() && !userInfo()?.isAgent
  );
  const state = useBriefStateQuery(forPerson);

  const call = useCallContextOptional();
  createDayClaim({
    state: () =>
      forPerson() && queryReadyGate(state) ? state.data : undefined,
    now: createClock(),
    // A window over a shared screen would show the person's mail to the call.
    suits: createInterruptionCheck(() => call?.isInCall() ?? false),
    claim: async (day) => {
      // A window that can't load must not use up the day.
      await loadDailyBriefWindow();
      return await claimBriefDay(day);
    },
    onGranted: () => fireAndForget(openDailyBrief('schedule'), 'daily-brief'),
  });
  return null;
}
