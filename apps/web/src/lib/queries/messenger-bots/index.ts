import { throwOnErr } from '@core/util/result';
import { Telemetry } from '@rox-one/observability';
import { externalChatsClient } from '@service-storage/external-chats';
import type { ExternalChatKind } from '@service-storage/generated/schemas/externalChatKind';
import type { ExternalChatProvider } from '@service-storage/generated/schemas/externalChatProvider';
import { messengerBotsClient as client } from '@service-storage/messenger-bots';
import { queryOptions, useMutation, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import { queryClient } from '../client';
import { invalidateExternalChatList } from '../external-chats';
import { messengerBotsKeys } from './keys';

/** How often an open page re-reads when a bot last synced; nothing pushes it. */
const STATUS_REFRESH_MS = 30_000;

/** What was entered and the server's words stay out of telemetry. */
function operation<T>(
  name: string,
  provider: ExternalChatProvider,
  run: () => Promise<T>
) {
  return Telemetry.span(`messenger_bot.${name}`, async (span) => {
    span.setAttr('messenger_bot.provider', provider);
    try {
      const result = await run();
      span.setAttr('messenger_bot.outcome', 'success');
      return result;
    } catch (error) {
      span.error('Messenger bot operation failed');
      throw error;
    }
  });
}

function botsOptions(userId: string) {
  return queryOptions({
    queryKey: messengerBotsKeys.bots(userId).queryKey,
    queryFn: () => throwOnErr(client.bots),
    enabled: !!userId,
    staleTime: 5_000,
    refetchInterval: STATUS_REFRESH_MS,
    refetchIntervalInBackground: false,
    throwOnError: false,
  });
}

function chatsOptions(
  userId: string,
  provider: ExternalChatProvider,
  enabled: boolean
) {
  return queryOptions({
    queryKey: messengerBotsKeys.chats(userId, provider).queryKey,
    queryFn: () => throwOnErr(() => client.chats(provider)),
    enabled: !!userId && enabled,
    staleTime: 10_000,
    throwOnError: false,
  });
}

/** The messengers that are on, and the signed-in person's bots. */
export function useMessengerBotsQuery(userId: Accessor<string>) {
  return useQuery(() => botsOptions(userId()));
}

/** The chats of one connected bot. */
export function useMessengerBotChatsQuery(
  userId: Accessor<string>,
  provider: Accessor<ExternalChatProvider>,
  enabled: Accessor<boolean>
) {
  return useQuery(() => chatsOptions(userId(), provider(), enabled()));
}

const invalidateBots = () =>
  queryClient.invalidateQueries({ queryKey: messengerBotsKeys._def });

export function useConnectMessengerBotMutation() {
  return useMutation(() => ({
    mutationFn: (input: {
      provider: ExternalChatProvider;
      fields: Record<string, string>;
    }) =>
      operation('connect', input.provider, () =>
        throwOnErr(() => client.connect(input.provider, input.fields))
      ),
    // The mutation holds what was typed, tokens included: drop it at once.
    gcTime: 0,
    onSuccess: invalidateBots,
  }));
}

export function useDisconnectMessengerBotMutation() {
  return useMutation(() => ({
    mutationFn: (input: {
      provider: ExternalChatProvider;
      generation: number;
    }) =>
      operation('disconnect', input.provider, () =>
        throwOnErr(() => client.disconnect(input.provider, input.generation))
      ),
    onSuccess: () =>
      Promise.all([invalidateBots(), invalidateExternalChatList()]),
  }));
}

/** Adds one of the bot's chats to Macro as an external chat. */
export function useAddMessengerBotChatMutation() {
  return useMutation(() => ({
    mutationFn: (chat: {
      provider: ExternalChatProvider;
      remoteId: string;
      kind: ExternalChatKind;
    }) =>
      operation('add_chat', chat.provider, () =>
        throwOnErr(() => externalChatsClient.add(chat))
      ),
    onSuccess: () =>
      Promise.all([invalidateBots(), invalidateExternalChatList()]),
  }));
}
