import { useDefaultTimeZone } from '@app/features/calendar-time-zone/calendar-time-zone';
import { useSchedulesQuery } from '@app/features/routines/queries/schedules';
import { useConnectors } from '@queries/connectors';
import type { Accessor } from 'solid-js';
import type {
  Belongings,
  BotProfileCapabilities,
  Read,
} from '../context/bot-profile-context';
import { useActivitySource, useWorkSteps } from './activity';
import { useApiKeySource } from './api-key';
import { useAutomationsSource, useRunsSource } from './automations';
import { useBotSource } from './bot';
import { useBotLogins, useBrowserSource, useSitesSource } from './browser';
import { bothReads, readOf } from './http';
import { useInitiativeSource } from './initiative';
import { useProfileLinks } from './links';
import { useMemoryRead, useMemorySource } from './memory';
import { usePermissionsSource } from './permissions';
import { useSkillsSource } from './skills';
import { useSpendSource } from './spend';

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

  const kept = bothReads(
    useBotLogins(botId),
    useMemoryRead(botId),
    (logins, memory) => ({
      logins: logins.length,
      memories: memory.own.length,
    })
  );

  return bothReads(
    readOf(automations, (all) =>
      all.filter((automation) => automation.bot?.bot_id === botId())
    ),
    kept,
    (owned, rest) => ({ automations: owned.length, ...rest })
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
  initiative: useInitiativeSource,
  apiKey: useApiKeySource,
  belongings: useBelongings,
  connectedApps: useConnectedApps,
  timeZone: useDefaultTimeZone,
  automations: useAutomationsSource,
  runs: useRunsSource,
  spend: useSpendSource,
  links: useProfileLinks,
  browser: useBrowserSource,
  sites: useSitesSource,
};
