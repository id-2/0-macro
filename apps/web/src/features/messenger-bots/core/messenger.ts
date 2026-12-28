import type { ConnectionState } from '@app/features/external-view/core/connection-state';
import type { ConnectionFact } from '@app/features/settings/connections/connection-facts';
import { t } from '@app/lib/i18n';
import { ThrownResultError } from '@core/util/result';
import type { ExternalChatProvider } from '@service-storage/generated/schemas/externalChatProvider';
import type { MessengerBotAccount } from '@service-storage/generated/schemas/messengerBotAccount';
import type { MessengerBotChat } from '@service-storage/generated/schemas/messengerBotChat';
import type { MessengerBotDescriptor } from '@service-storage/generated/schemas/messengerBotDescriptor';
import type { MessengerBots } from '@service-storage/generated/schemas/messengerBots';
import { match } from 'ts-pattern';

/** A messenger people reach through a bot of their own. */
export type Messenger = Exclude<ExternalChatProvider, 'whatsapp'>;

export const MESSENGERS = [
  'telegram',
  'max',
  'vk_teams',
  'bitrix24',
  'lark',
] as const satisfies readonly Messenger[];

/** What the page knows about one messenger; a failed read is `unknown`. */
export type MessengerStatus =
  | { kind: 'checking' }
  | { kind: 'unknown' }
  /** This Rox has the messenger turned off. */
  | {
      kind: 'off';
      /** A bot connected before that; it can still be disconnected. */
      account?: MessengerBotAccount;
    }
  | {
      kind: 'not-connected';
      descriptor: MessengerBotDescriptor;
      /** The messenger refused the token of the bot connected before. */
      signedOut: boolean;
    }
  | {
      kind: 'connected';
      descriptor: MessengerBotDescriptor;
      account: MessengerBotAccount;
    };

export function messengerStatus(
  provider: Messenger,
  read: { isPending: boolean; data: MessengerBots | undefined }
): MessengerStatus {
  if (!read.data) return { kind: read.isPending ? 'checking' : 'unknown' };
  const descriptor = read.data.messengers.find(
    (messenger) => messenger.provider === provider
  );
  const account = read.data.accounts.find((bot) => bot.provider === provider);
  if (!descriptor)
    return {
      kind: 'off',
      account: account?.state === 'connected' ? account : undefined,
    };
  if (account?.state === 'connected')
    return { kind: 'connected', descriptor, account };
  return {
    kind: 'not-connected',
    descriptor,
    signedOut: account?.state === 'signed_out',
  };
}

/** The same in the sidebar's words; a messenger that is off can't connect. */
export function sidebarState(status: MessengerStatus): ConnectionState {
  return match(status)
    .with({ kind: 'checking' }, () => 'checking' as const)
    .with({ kind: 'unknown' }, () => 'unknown' as const)
    .with({ kind: 'connected' }, () => 'connected' as const)
    .with({ kind: 'off' }, () => 'not-connected' as const)
    .with({ kind: 'not-connected' }, ({ signedOut }) =>
      signedOut ? ('signed-out' as const) : ('not-connected' as const)
    )
    .exhaustive();
}

/** What the person enters, by the names the server lists. */
export function fieldLabel(name: string): string {
  return match(name)
    .with('token', () => t('messengerBots.fieldToken'))
    .with('server_url', () => t('messengerBots.fieldServer'))
    .with('webhook_url', () => t('messengerBots.fieldWebhook'))
    .with('app_id', () => 'App ID')
    .with('app_secret', () => 'App Secret')
    .otherwise(() => name);
}

/** The shape of a value that isn't secret or can't be guessed. */
export function fieldPlaceholder(name: string): string | undefined {
  return match(name)
    .with('server_url', () => 'https://')
    .with('webhook_url', () => 'https://…/rest/1/…/')
    .with('app_id', () => 'cli_…')
    .otherwise(() => undefined);
}

/** How to get what the form asks for, in the messenger's own menus. */
export function setupSteps(provider: Messenger): string[] {
  return match(provider)
    .with('telegram', () => [
      t('messengerBots.telegramStepCreate'),
      t('messengerBots.telegramStepToken'),
      t('messengerBots.telegramStepAdd'),
    ])
    .with('max', () => [
      t('messengerBots.maxStepCreate'),
      t('messengerBots.maxStepToken'),
      t('messengerBots.maxStepAdd'),
    ])
    .with('vk_teams', () => [
      t('messengerBots.vkTeamsStepCreate'),
      t('messengerBots.vkTeamsStepToken'),
      t('messengerBots.vkTeamsStepAdd'),
    ])
    .with('bitrix24', () => [
      t('messengerBots.bitrixStepCreate'),
      t('messengerBots.bitrixStepToken'),
      t('messengerBots.bitrixStepAdd'),
    ])
    .with('lark', () => [
      t('messengerBots.larkStepCreate'),
      t('messengerBots.larkStepScopes'),
      t('messengerBots.larkStepToken'),
      t('messengerBots.larkStepAdd'),
    ])
    .exhaustive();
}

function accessFact(provider: Messenger): string {
  return match(provider)
    .with('telegram', () => t('messengerBots.telegramAccess'))
    .with('max', () => t('messengerBots.maxAccess'))
    .with('vk_teams', () => t('messengerBots.vkTeamsAccess'))
    .with('bitrix24', () => t('messengerBots.bitrixAccess'))
    .with('lark', () => t('messengerBots.larkAccess'))
    .exhaustive();
}

function syncFact(provider: Messenger): string {
  return match(provider)
    .with('telegram', () => t('messengerBots.telegramSync'))
    .with('max', () => t('messengerBots.maxSync'))
    .with('vk_teams', () => t('messengerBots.vkTeamsSync'))
    .with('bitrix24', () => t('messengerBots.bitrixSync'))
    .with('lark', () => t('messengerBots.larkSync'))
    .exhaustive();
}

function fileLimits(provider: Messenger): string {
  return match(provider)
    .with('telegram', () => t('messengerBots.telegramFiles'))
    .with('bitrix24', () => t('messengerBots.bitrixFiles'))
    .with('lark', () => t('messengerBots.larkFiles'))
    .with('max', 'vk_teams', () => t('messengerBots.files'))
    .exhaustive();
}

/** What a refused access means, and what entering another one does. */
export function signedOutText(provider: Messenger, label: string): string {
  return provider === 'bitrix24'
    ? t('messengerBots.bitrixSignedOutBody')
    : t('messengerBots.signedOutBody', { provider: label });
}

/** What disconnecting this messenger's bot does and leaves. */
export function disconnectFact(provider: Messenger, label: string): string {
  return provider === 'bitrix24'
    ? t('messengerBots.bitrixDisconnect')
    : t('messengerBots.disconnectFact', { provider: label });
}

/**
 * What connecting this messenger's bot means, read before it is connected and
 * again before it is disconnected. Each line states what the adapter does.
 */
export function botFacts(
  descriptor: MessengerBotDescriptor,
  provider: Messenger,
  label: string
): ConnectionFact[] {
  const { textLimitChars, mutationWindowSeconds } = descriptor.capabilities;
  const limits = [
    textLimitChars
      ? t('messengerBots.textLimit', { count: textLimitChars })
      : undefined,
    fileLimits(provider),
    t('messengerBots.fileTypes'),
    t('messengerBots.changeLimit', {
      count: Math.round(mutationWindowSeconds / 60),
    }),
    t('messengerBots.unsupported'),
  ];
  return [
    { id: 'owner', text: t('messengerBots.ownerFact', { provider: label }) },
    { id: 'access', text: accessFact(provider) },
    { id: 'sync', text: syncFact(provider) },
    {
      id: 'history',
      text:
        provider === 'lark'
          ? t('messengerBots.larkHistory')
          : t('messengerBots.historyFact'),
    },
    { id: 'limits', text: limits.filter(Boolean).join(' ') },
    { id: 'disconnect', text: disconnectFact(provider, label) },
  ];
}

/** What is said when the connected bot can't be read now. */
export function accountProblem(
  account: MessengerBotAccount,
  label: string
): string | undefined {
  if (!account.lastError) return undefined;
  return match(account.lastError)
    .with('bot_in_use', () => t('messengerBots.inUse', { provider: label }))
    .with('bot_not_active', () => t('messengerBots.notActive'))
    .with('bot_not_allowed', () =>
      t('messengerBots.notAllowed', { provider: label })
    )
    .with('rate_limited', () =>
      t('messengerBots.syncLimited', { provider: label })
    )
    .with('messenger_unavailable', () =>
      t('messengerBots.syncUnavailable', { provider: label })
    )
    .otherwise(() => t('messengerBots.syncFailed', { provider: label }));
}

/** The code of a failed request, DSS's own or a transport error's. */
export function failureCode(error: unknown): string | undefined {
  return error instanceof ThrownResultError ? error.errors[0]?.code : undefined;
}

/** Why the bot was not connected; `code` is DSS's or a transport error's. */
export function connectFailure(
  code: string | undefined,
  provider: Messenger,
  label: string
): string {
  return match(code)
    .with('invalid_input', () =>
      match(provider)
        .with('bitrix24', () => t('messengerBots.invalidWebhook'))
        .with('vk_teams', () => t('messengerBots.invalidServer'))
        .otherwise(() => t('messengerBots.invalidFields'))
    )
    .with('token_refused', () =>
      match(provider)
        .with('bitrix24', () => t('messengerBots.webhookRefused'))
        .with('lark', () => t('messengerBots.appRefused'))
        .otherwise(() => t('messengerBots.tokenRefused', { provider: label }))
    )
    .with('bot_in_use', () => t('messengerBots.inUse', { provider: label }))
    .with('bot_not_active', () => t('messengerBots.notActive'))
    .with('bot_not_allowed', () =>
      t('messengerBots.notAllowed', { provider: label })
    )
    .with('conflict', () => t('messengerBots.alreadyConnected'))
    .with('rate_limited', () =>
      t('messengerBots.connectLimited', { provider: label })
    )
    .with('messenger_unavailable', 'temporarily_unavailable', () =>
      t('messengerBots.unavailable', { provider: label })
    )
    .with('not_found', 'NOT_FOUND', () =>
      t('messengerBots.offBody', { provider: label })
    )
    .with('NETWORK_ERROR', () => t('messengerBots.unreachable'))
    .otherwise(() => t('messengerBots.connectFailed', { provider: label }));
}

/** Why a chat was not added. */
export function addFailure(code: string | undefined): string {
  return match(code)
    .with(
      'cannot_add_not_in_chat_list',
      'cannot_add_not_in_group',
      'not_found',
      'NOT_FOUND',
      () => t('messengerBots.addGone')
    )
    .with('conflict', 'CONFLICT', () => t('messengerBots.addAlready'))
    .with('disconnected', () => t('messengerBots.addDisconnected'))
    .with('rate_limited', () => t('messengerBots.addLimited'))
    .with('NETWORK_ERROR', () => t('messengerBots.unreachable'))
    .otherwise(() => t('messengerBots.addFailed'));
}

/** Chats matching a search, direct ones apart, in the server's order. */
export function chatGroups(
  chats: readonly MessengerBotChat[],
  query: string
): { direct: MessengerBotChat[]; groups: MessengerBotChat[] } {
  const wanted = query.trim().toLowerCase();
  const shown = wanted
    ? chats.filter((chat) => chat.name.toLowerCase().includes(wanted))
    : chats;
  return {
    direct: shown.filter((chat) => chat.kind === 'direct'),
    groups: shown.filter((chat) => chat.kind === 'group'),
  };
}

/** Why a chat's list is empty, and what makes chats appear. */
export function emptyChats(provider: Messenger, label: string): string {
  return provider === 'lark'
    ? t('messengerBots.emptyLark')
    : t('messengerBots.empty', { provider: label });
}
