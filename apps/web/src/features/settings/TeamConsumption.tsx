import { usePending } from '@app/observability/flow';
import { getDisplayName, getShownEmail, tryRoxId } from '@core/user';
import { thrownResultErrorHasCode } from '@core/util/result';
import { useTeamConsumptionQuery } from '@queries/team/consumption';
import { createSignal } from 'solid-js';
import { match } from 'ts-pattern';
import {
  type ConsumptionReport,
  type MemberIdentity,
  TeamConsumptionSection,
} from './components/team-consumption-section';
import {
  type ConsumptionPeriod,
  isPeriodTooLong,
  lastMonth,
  type PeriodChoice,
  thisMonth,
  utcToday,
} from './core/team-consumption';

function identityOf(userId: string): MemberIdentity {
  const id = tryRoxId(userId);
  const name = getDisplayName(id);
  const email = getShownEmail(id);
  return email === name ? { name } : { name, email };
}

/** Usage by person of the viewer's current team, which they must own. */
export function TeamConsumption(props: { teamId: string }) {
  // Moves on a refresh, so a page left open overnight gets the new day.
  const [now, setNow] = createSignal(new Date());
  const [choice, setChoice] = createSignal<PeriodChoice>('thisMonth');
  const [custom, setCustom] = createSignal<ConsumptionPeriod>(thisMonth(now()));
  const period = () =>
    match(choice())
      .with('thisMonth', () => thisMonth(now()))
      .with('lastMonth', () => lastMonth(now()))
      .with('custom', custom)
      .exhaustive();
  const query = useTeamConsumptionQuery(() =>
    isPeriodTooLong(period())
      ? undefined
      : { teamId: props.teamId, ...period() }
  );
  usePending(
    'settings.team_consumption',
    () => !isPeriodTooLong(period()) && query.isPending
  );
  const state = (): ConsumptionReport => {
    if (query.isPending) {
      return { status: 'loading' };
    }
    // A failed refresh keeps the report that was read before it.
    if (query.data) return { status: 'ready', report: query.data };
    return thrownResultErrorHasCode(query.error, 'TOO_SLOW')
      ? { status: 'tooSlow' }
      : { status: 'error' };
  };

  return (
    <TeamConsumptionSection
      choice={choice()}
      onChoice={(next) => {
        // A custom period starts from the one on screen.
        if (next === 'custom') setCustom(period());
        setChoice(next);
      }}
      period={period()}
      onPeriod={setCustom}
      today={utcToday(now())}
      state={state()}
      refreshing={query.isFetching}
      refreshFailed={query.isRefetchError}
      onRefresh={() => {
        const before = period();
        setNow(new Date());
        // A new day is a new period, which reads by itself.
        if (before.to === period().to) query.refetch();
      }}
      identityOf={identityOf}
    />
  );
}
