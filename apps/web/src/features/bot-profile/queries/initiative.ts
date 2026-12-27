import { queryClient } from '@queries/client';
import { queryOptions, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import type { InitiativeSource } from '../context/bot-profile-context';
import { outcomeOf, read, readOf, send } from './http';
import { botProfileKeys } from './keys';

const HOST = 'scheduled-action';

type Initiative = { enabled: boolean };

const path = (botId: string) => `/scheduled-actions/initiative/bots/${botId}`;

function initiativeQueryOptions(botId: string) {
  return queryOptions({
    queryKey: botProfileKeys.initiative(botId).queryKey,
    queryFn: ({ signal }) => read<Initiative>(HOST, path(botId), signal),
    refetchOnMount: 'always',
  });
}

export function useInitiativeSource(botId: Accessor<string>): InitiativeSource {
  const initiative = useQuery(() => initiativeQueryOptions(botId()));

  return {
    initiative: readOf(initiative, ({ enabled }) => ({ enabled })),
    setEnabled: async (enabled) => {
      const id = botId();
      const sent = await send<Initiative>(HOST, 'PUT', path(id), { enabled });
      if (sent.ok)
        queryClient.setQueryData(
          initiativeQueryOptions(id).queryKey,
          sent.data
        );
      return outcomeOf(sent);
    },
  };
}
