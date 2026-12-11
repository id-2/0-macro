// Web state & opaque secret-ref helpers for `rox.im-bots` (D25).
// Plaintext secrets are never stored in browser storage.

import type { Host } from '@macro-inc/extension-sdk';

export const BOTS_KEY = 'im-bots/list';

export type BotPlatform =
  | 'feishu'
  | 'lark'
  | 'qq'
  | 'simulator-feishu'
  | 'simulator-qq';

export interface BotSummary {
  readonly botId: string;
  readonly label: string;
  readonly platform: BotPlatform;
  readonly appId: string;
  /** Opaque `secrets.use` reference only (`im-bots/<botId>`), never plaintext. */
  readonly secretRef: string;
  readonly state: 'running' | 'stopped' | 'failed';
  readonly accessMode: 'owner' | 'everyone';
}

export function imChatKey(botId: string, chatId: string): string {
  return `${botId}|${chatId}`;
}

export function imMessageKey(botId: string, eventId: string): string {
  return `${botId}|${eventId}`;
}

export function makeSecretRef(botId: string): string {
  return `im-bots/${botId}`;
}

export function isSimulatedPlatform(platform: BotPlatform): boolean {
  return platform === 'simulator-feishu' || platform === 'simulator-qq';
}

export async function loadBots(host: Host): Promise<BotSummary[]> {
  return (await host.storage.get<BotSummary[]>(BOTS_KEY))?.value ?? [];
}

export async function saveBot(
  host: Host,
  bot: BotSummary
): Promise<BotSummary[]> {
  const liveChannels = host.settings.get<boolean>('live-channels') === true;
  if (!isSimulatedPlatform(bot.platform) && !liveChannels) {
    throw new Error('error_live_disabled');
  }
  const existing = await loadBots(host);
  if (existing.some((b) => b.appId === bot.appId && b.botId !== bot.botId)) {
    throw new Error('error_conflict');
  }
  const next = [...existing.filter((b) => b.botId !== bot.botId), bot];
  await host.storage.set(BOTS_KEY, next);
  return next;
}

export async function removeBotFromList(
  host: Host,
  botId: string
): Promise<BotSummary[]> {
  const existing = await loadBots(host);
  const next = existing.filter((b) => b.botId !== botId);
  await host.storage.set(BOTS_KEY, next);
  return next;
}

export async function clearImBotsData(host: Host): Promise<void> {
  const keys = await host.storage.list({ prefix: 'im-bots/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
}
