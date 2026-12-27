import { readBlockReasons } from '@app/features/routines/core/block-reasons';
import { isClaimActive } from '@app/features/routines/core/claim';
import { scheduledActionKeys } from '@app/features/routines/queries/keys';
import { toHistoryRecord } from '@app/features/routines/queries/run-resource';
import {
  invalidateSchedules,
  useSchedulesQuery,
} from '@app/features/routines/queries/schedules';
import { fireAndForget } from '@core/util/fireAndForget';
import { throwOnErr } from '@core/util/result';
import { useAgentsQuery } from '@queries/agents/agents';
import { queryReadyGate } from '@queries/gate';
import { scheduledActionClient } from '@service-scheduled-action/client';
import type {
  ActionTrigger,
  ExecutionRecordResponse,
  RunCosts,
  ScheduledActionResponse,
} from '@service-scheduled-action/generated/schemas';
import {
  queryOptions,
  type UseQueryResult,
  useQueries,
} from '@tanstack/solid-query';
import { type Accessor, createMemo } from 'solid-js';
import type {
  AutomationsSource,
  Read,
  RunsSource,
} from '../context/bot-profile-context';
import type {
  Automation,
  AutomationRuns,
  AutomationTrigger,
  EventFiring,
  OtherAutomation,
} from '../schedule/automations';
import { bothReads, outcomeOf, readNullable, readOf, send } from './http';
import { botProfileKeys } from './keys';

const HOST = 'scheduled-action';

/** How often runs are read again while the schedule is open. */
const RUNS_POLL_MS = 60_000;

function toTriggers(trigger: ActionTrigger): AutomationTrigger[] {
  const each = trigger.type === 'multiple' ? trigger.triggers : [trigger];
  return each.flatMap((one): AutomationTrigger[] => {
    if (one.type === 'cron')
      return [{ kind: 'schedule', cron: one.schedule, timeZone: one.timezone }];
    if (one.type === 'once') return [{ kind: 'once', at: one.at }];
    if (one.type === 'events')
      return one.filters.map((filter) => ({
        kind: 'event',
        events: filter.events,
        ids: filter.ids ?? undefined,
        inboxes: filter.inboxes?.length ? filter.inboxes : undefined,
      }));
    return [];
  });
}

function toAutomation(schedule: ScheduledActionResponse): Automation {
  const triggers = toTriggers(schedule.trigger);
  return {
    id: schedule.id ?? '',
    name: schedule.name,
    createdAt: schedule.created_at,
    enabled: schedule.enabled,
    finished:
      triggers.every(({ kind }) => kind === 'once') &&
      !schedule.next_run_at &&
      !isClaimActive(schedule.claimed),
    priority: schedule.bot?.priority ?? 'normal',
    blockReasons: readBlockReasons(schedule),
    triggers,
  };
}

export function useAutomationsSource(
  botId: Accessor<string>
): AutomationsSource {
  const schedules = useSchedulesQuery(() => true);
  const agents = useAgentsQuery();
  const botName = (id: string) =>
    queryReadyGate(agents)
      ? agents.data.find(({ bot }) => bot.id === id)?.bot.name
      : undefined;

  const automations = createMemo(() => {
    if (!queryReadyGate(schedules)) return undefined;
    const id = botId();
    const own: Automation[] = [];
    const others: OtherAutomation[] = [];
    for (const schedule of schedules.data) {
      const owner = schedule.bot?.bot_id;
      if (!owner) continue;
      const automation = toAutomation(schedule);
      if (owner === id) own.push(automation);
      else
        others.push({
          id: automation.id,
          name: automation.name,
          botName: botName(owner) ?? '',
          enabled: automation.enabled && !automation.finished,
          triggers: automation.triggers,
        });
    }
    return { own, others };
  });

  return {
    automations: {
      status: readOf(schedules, () => true).status,
      data: automations,
      retry: () => fireAndForget(schedules.refetch(), 'bot-profile'),
    },
    setPriority: async (automationId, priority) => {
      const sent = await send(
        HOST,
        'PUT',
        `/scheduled-actions/${automationId}/preferences`,
        { priority }
      );
      // The limit stops automations by priority, so what holds it can change.
      await invalidateSchedules();
      return outcomeOf(sent);
    },
  };
}

function runCostsQueryOptions(automationId: string) {
  return queryOptions({
    queryKey: botProfileKeys.runCosts(automationId).queryKey,
    queryFn: ({ signal }) =>
      readNullable<RunCosts>(
        HOST,
        `/scheduled-actions/${automationId}/run-costs`,
        signal
      ),
    refetchOnMount: 'always',
  });
}

/** The automation page's own history, so both show the same runs. */
function historyQueryOptions(automationId: string) {
  return queryOptions({
    queryKey: scheduledActionKeys.history({ scheduleId: automationId })
      .queryKey,
    queryFn: () =>
      throwOnErr(
        async () =>
          await scheduledActionClient.listHistory({ scheduleId: automationId })
      ),
    refetchOnMount: 'always',
    refetchInterval: RUNS_POLL_MS,
  });
}

/** The times events set the automation off; runs by hand and trials are not
 *  among them. */
function toFirings(history: readonly ExecutionRecordResponse[]): EventFiring[] {
  return history.flatMap((record): EventFiring[] => {
    const { run, skipped, startedAt } = toHistoryRecord(record);
    const at = Date.parse(startedAt ?? '');
    if (Number.isNaN(at)) return [];
    if (skipped) return [{ at, skipped: true }];
    return run?.start.kind === 'event' && !isTrial(record.result)
      ? [{ at, skipped: false }]
      : [];
  });
}

function isTrial(result: unknown): boolean {
  if (typeof result !== 'object' || result === null || !('run' in result))
    return false;
  const { run } = result;
  return (
    typeof run === 'object' &&
    run !== null &&
    'dry_run' in run &&
    run.dry_run === true
  );
}

/** One read of the same thing for each automation: ready once all are. */
function readAll<T, U>(
  ids: Accessor<readonly string[]>,
  queries: readonly UseQueryResult<T>[],
  select: (data: T) => U
): Read<Record<string, U>> {
  // The results follow the ids a moment later.
  const reads = () => ids().map((_, index) => queries[index]);
  return {
    status: () => {
      const all = reads();
      if (all.some((query) => query?.isLoadingError)) return 'failed';
      return all.every((query) => query && queryReadyGate(query))
        ? 'ready'
        : 'loading';
    },
    data: createMemo(() => {
      const found: Record<string, U> = {};
      for (const [index, id] of ids().entries()) {
        const query = queries[index];
        if (!query || !queryReadyGate(query)) return undefined;
        found[id] = select(query.data);
      }
      return found;
    }),
    retry: () => {
      for (const query of queries)
        if (query.isError) fireAndForget(query.refetch(), 'bot-profile');
    },
  };
}

/** What the latest runs of each automation cost; null for one that never ran. */
export function useRunCosts(
  ids: Accessor<readonly string[]>
): Read<Record<string, RunCosts | null>> {
  const costs = useQueries(() => ({
    queries: ids().map(runCostsQueryOptions),
  }));
  return readAll(ids, costs, (found) => found);
}

export function useRunsSource(
  automations: Accessor<readonly Automation[]>
): RunsSource {
  const ids = createMemo(() => automations().map(({ id }) => id));
  const waiting = createMemo(() =>
    automations()
      .filter(({ triggers }) => triggers.some(({ kind }) => kind === 'event'))
      .map(({ id }) => id)
  );
  const costs = useRunCosts(ids);
  const histories = useQueries(() => ({
    queries: waiting().map(historyQueryOptions),
  }));

  return bothReads(
    costs,
    readAll(waiting, histories, toFirings),
    (found, firings): AutomationRuns => ({ costs: found, firings })
  );
}
