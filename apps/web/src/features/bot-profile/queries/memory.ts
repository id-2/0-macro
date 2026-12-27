import { queryClient } from '@queries/client';
import type { MemoryEdit } from '@service-cognition/generated/schemas/memoryEdit';
import type { MemoryEntriesResponse } from '@service-cognition/generated/schemas/memoryEntriesResponse';
import { queryOptions, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import type {
  MemorySource,
  Outcome,
  Read,
} from '../context/bot-profile-context';
import type { BotMemory } from '../core/memory';
import { outcomeOf, read, readOf, send } from './http';
import { botProfileKeys } from './keys';

const HOST = 'cognition-service';

function memoryQueryOptions(botId: string) {
  return queryOptions({
    queryKey: botProfileKeys.memory(botId).queryKey,
    queryFn: ({ signal }) =>
      read<MemoryEntriesResponse>(
        HOST,
        `/memory/entries?botId=${encodeURIComponent(botId)}`,
        signal
      ),
    // Bots write between visits.
    refetchOnMount: 'always',
    refetchOnWindowFocus: true,
  });
}

export function useMemoryRead(botId: Accessor<string>): Read<BotMemory> {
  const query = useQuery(() => memoryQueryOptions(botId()));
  return readOf(query, ({ general, bot }) => ({
    shared: general,
    own: bot ?? [],
  }));
}

/** Every bot's read holds the shared part, so all are read again; after a
 *  refusal too, as what is shown may be old. */
async function changeMemory(
  method: 'PATCH' | 'DELETE',
  path: string,
  body?: object
): Promise<Outcome> {
  const sent = await send(HOST, method, path, body);
  await queryClient.invalidateQueries({ queryKey: botProfileKeys.memory._def });
  return outcomeOf(sent);
}

function changeShared(revision: number, edit: MemoryEdit) {
  return changeMemory('PATCH', '/memory/explicit', { revision, edit });
}

export function useMemorySource(botId: Accessor<string>): MemorySource {
  return {
    memory: useMemoryRead(botId),
    editShared: (line, revision, content) =>
      changeShared(revision, { action: 'replace', line, content }),
    removeShared: (line, revision) =>
      changeShared(revision, { action: 'delete', line }),
    editOwn: (id, content) =>
      changeMemory('PATCH', `/memory/entries/${id}`, { content }),
    removeOwn: (id) => changeMemory('DELETE', `/memory/entries/${id}`),
  };
}
