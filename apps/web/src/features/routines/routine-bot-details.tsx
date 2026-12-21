import {
  useAutomationsSource,
  useRunCosts,
  useRunsSource,
} from '@app/features/bot-profile/queries/automations';
import { useRecipientNames } from '@app/features/bot-profile/queries/permissions';
import { useBotSpendLimit } from '@app/features/bot-profile/queries/spend';
import {
  comparable,
  guessCost,
  overlaps,
} from '@app/features/bot-profile/schedule/automations';
import { overlapInWords } from '@app/features/bot-profile/schedule/words';
import { PrioritySelect } from '@app/features/bot-profile/spend/automation-row';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { createMemo, Show } from 'solid-js';
import {
  RoutineBotCard,
  type RunForecast,
} from './components/routine-bot-card';
import type { RoutineBotDetailsProps } from './context/routine-slots';
import { draftedKinds, showsDrafts } from './core/dry-run';
import { frequencyLimits } from './core/frequency';
import { getErrorMessage } from './core/routine-draft';
import { useSetQuietMutation } from './queries/quiet';

/** The bot's side of a routine on its page, over the bot profile's services. */
export function RoutineBotDetails(props: RoutineBotDetailsProps) {
  const source = useAutomationsSource(() => props.bot.id);
  const automation = createMemo(() =>
    source.automations.data()?.own.find(({ id }) => id === props.routineId)
  );
  const runs = useRunsSource(() => {
    const one = automation();
    return one ? [one] : [];
  });
  const costs = () => runs.data()?.costs[props.routineId] ?? undefined;
  // Asked only for a routine that never ran, whose cost is not known yet.
  const comparedIds = createMemo(() => {
    const all = source.automations.data();
    const one = automation();
    if (!all || !one || !runs.data() || costs()) return [];
    const rest = all.own.filter(({ id }) => id !== one.id);
    return comparable(one.triggers, [...rest, ...all.others]).map(
      ({ id }) => id
    );
  });
  const compared = useRunCosts(comparedIds);
  const limit = useBotSpendLimit(() => props.bot.id);
  const recipientName = useRecipientNames();
  const quiet = useSetQuietMutation({
    onError: (error) =>
      toast.alert(t('routinesList.quietFailed'), {
        subtext: getErrorMessage(error),
      }),
  });

  const forecast = (): RunForecast => {
    const reads = [source.automations, runs];
    if (reads.some((read) => read.status() === 'failed'))
      return { status: 'failed' };
    // Without the routine among its bot's there is nothing to ask costs for.
    if (!runs.data() || !automation()) return { status: 'loading' };
    const spend = limit.data();
    return {
      status: 'ready',
      costs: costs(),
      guess: guessCost(Object.values(compared.data() ?? {})),
      capMicros: spend?.bot.caps.runMicros ?? spend?.defaultRunCapMicros,
    };
  };

  /** Told before it is turned on too, as if it were on. */
  const shared = createMemo(() => {
    const all = source.automations.data();
    const one = automation();
    if (!all || !one) return [];
    return overlaps({ own: [{ ...one, enabled: true }], others: all.others });
  });

  const actions = () => {
    const run = props.run;
    if (!run || !showsDrafts(run)) return undefined;
    return draftedKinds(run.drafts).map((kind) => ({
      ...kind,
      recipients: kind.recipients.map(recipientName),
    }));
  };

  return (
    <RoutineBotCard
      forecast={forecast()}
      onRetryForecast={() => {
        for (const read of [source.automations, runs])
          if (read.status() === 'failed') read.retry();
      }}
      actions={actions()}
      frequency={frequencyLimits(props.triggers)}
      overlaps={shared().map(overlapInWords)}
      priority={
        <Show when={automation()}>
          {(one) => <PrioritySelect automation={one()} source={source} />}
        </Show>
      }
      quiet={quiet.isPending ? !!quiet.variables?.quiet : props.bot.quiet}
      quietPending={quiet.isPending}
      onQuiet={(next) =>
        quiet.mutate({ scheduleId: props.routineId, quiet: next })
      }
    />
  );
}
