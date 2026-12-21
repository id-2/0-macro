import { Bot } from '../../entities/bots/bot';
import type { RoxClient } from '../../utils/client';
import type { RoxEvent } from '../types';

export type BotEvent = Extract<RoxEvent, { event_type: `bot.${string}` }>;

/** Attach the bot handle to a bot lifecycle event. */
export function hydrateBotEvent(client: RoxClient, event: BotEvent) {
  return {
    event_type: event.event_type,
    metadata: event.metadata,
    bot: Bot.byId(client, event.metadata.bot_id),
  };
}
