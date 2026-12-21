import { useSchedulesQuery } from '@app/features/routines/queries/schedules';
import { useConnectors } from '@queries/connectors';
import type { Accessor } from 'solid-js';
import type {
  Belongings,
  BotProfileCapabilities,
  Read,
} from '../context/bot-profile-context';
import { useActivitySource, useWorkSteps } from './activity';
import { useBotSource } from './bot';
import { bothReads, readOf } from './http';
import { useMemoryRead, useMemorySource } from './memory';
import { usePermissionsSource } from './permissions';
import { useSkillsSource } from './skills';

function useConnectedApps(): Read<string[]> {
  const connectors = useConnectors();

  return {
    status: () => {
      if (connectors.ready()) return 'ready';
      return connectors.error() ? 'failed' : 'loading';
    },
    data: () =>
      connectors.ready()
        ? connectors
            .list()
            .filter((connector) => connector.status === 'connected')
            .map((connector) => connector.name)
        : undefined,
    retry: connectors.retry,
  };
}

function useBelongings(botId: Accessor<string>): Read<Belongings> {
  const automations = useSchedulesQuery(() => true);

  return bothReads(
    readOf(automations, (all) =>
      all.filter((automation) => automation.bot?.bot_id === botId())
    ),
    useMemoryRead(botId),
    (owned, memory) => ({
      automations: owned.length,
      // A bot can't sign in to sites yet, so none has a login.
      logins: 0,
      memories: memory.own.length,
    })
  );
}

/** The profile over the app's services. */
export const botProfileCapabilities: BotProfileCapabilities = {
  bot: useBotSource,
  activity: useActivitySource,
  steps: useWorkSteps,
  memory: useMemorySource,
  skills: useSkillsSource,
  permissions: usePermissionsSource,
  belongings: useBelongings,
  connectedApps: useConnectedApps,
};
