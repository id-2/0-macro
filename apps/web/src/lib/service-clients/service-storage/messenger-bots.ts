/** DSS's `/messenger-bots` routes: a person's own bots at messengers. */
import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import type { ResultError } from '@core/util/result';
import { type BaseFetchErrorCode, statusError } from '@core/util/safeFetch';
import { z } from 'zod';
import type { ExternalChatProvider } from './generated/schemas/externalChatProvider';
import type { MessengerBotAccount } from './generated/schemas/messengerBotAccount';
import type { MessengerBotChat } from './generated/schemas/messengerBotChat';
import type { MessengerBotConnect } from './generated/schemas/messengerBotConnect';
import type { MessengerBotDisconnect } from './generated/schemas/messengerBotDisconnect';
import type { MessengerBots } from './generated/schemas/messengerBots';

/** `BotError::code()` and what the connect route adds; DSS answers `{ code, message }`. */
export const messengerBotErrorCodes = [
  'invalid_input',
  'token_refused',
  'bot_in_use',
  'bot_not_active',
  'bot_not_allowed',
  'messenger_refused',
  'messenger_unavailable',
  'rate_limited',
  'conflict',
  'forbidden',
  'not_found',
  'temporarily_unavailable',
  'internal_error',
] as const;
export type MessengerBotErrorCode = (typeof messengerBotErrorCodes)[number];

const errorBody = z.object({
  code: z.enum(messengerBotErrorCodes),
  message: z.string(),
});

async function errorResponseHandler(
  response: Response
): Promise<ResultError<MessengerBotErrorCode | BaseFetchErrorCode>> {
  try {
    const body = errorBody.safeParse(await response.json());
    if (body.success) return body.data;
  } catch {
    // Not DSS's error body, such as a gateway timeout page.
  }
  return statusError(response.status);
}

const root = `${SERVER_HOSTS['document-storage-service']}/messenger-bots`;

export const messengerBotsClient = {
  /** The messengers this deployment turned on, and the caller's bots. */
  bots: () => fetchWithToken<MessengerBots>(root),
  /** The entered values, tokens included, go in the body and come back never. */
  connect: (provider: ExternalChatProvider, fields: Record<string, string>) =>
    fetchWithToken<MessengerBotAccount, MessengerBotErrorCode>(
      `${root}/${provider}/connect`,
      {
        method: 'POST',
        body: JSON.stringify({ fields } satisfies MessengerBotConnect),
        headers: { 'Content-Type': 'application/json' },
        errorResponseHandler,
      }
    ),
  disconnect: (provider: ExternalChatProvider, generation: number) =>
    fetchWithToken<Record<string, never>, MessengerBotErrorCode>(
      `${root}/${provider}/disconnect`,
      {
        method: 'POST',
        body: JSON.stringify({ generation } satisfies MessengerBotDisconnect),
        headers: { 'Content-Type': 'application/json' },
        errorResponseHandler,
      }
    ),
  /** The chats the caller's connected bot is in. */
  chats: (provider: ExternalChatProvider) =>
    fetchWithToken<MessengerBotChat[]>(`${root}/${provider}/chats`),
};
