import type { BotLogin } from '@service-storage/generated/schemas/botLogin';
import type { BotSite } from '@service-storage/generated/schemas/botSite';
import type { BotBrowser, HandBack, ScreenMode } from '../browser/browser';
import { read, send } from './http';

// The routes of a bot's browser, typed by hand until the generated client of
// document storage has them all. Only this file knows their paths and shapes.

const HOST = 'document-storage-service';

const browserPath = (botId: string) =>
  `/bots/${encodeURIComponent(botId)}/browser`;
const sessionPath = (botId: string, sessionId: string) =>
  `${browserPath(botId)}/sessions/${encodeURIComponent(sessionId)}`;

export const browserClient = {
  browser: (botId: string, signal: AbortSignal) =>
    read<BotBrowser>(HOST, browserPath(botId), signal),

  /** The answer is a key to the bot's browser: never cache or log it. */
  openScreen: (botId: string, sessionId: string, mode: ScreenMode) =>
    send<{ url: string }>(
      HOST,
      'POST',
      `${sessionPath(botId, sessionId)}/screen`,
      { mode }
    ),

  watching: (botId: string, sessionId: string) =>
    send(HOST, 'PUT', `${sessionPath(botId, sessionId)}/presence`),

  take: (botId: string, sessionId: string) =>
    send(HOST, 'POST', `${sessionPath(botId, sessionId)}/takeover`),

  handBack: (botId: string, sessionId: string, outcome: HandBack) =>
    send(HOST, 'POST', `${sessionPath(botId, sessionId)}/handback`, {
      outcome,
    }),

  close: (botId: string, sessionId: string) =>
    send(HOST, 'DELETE', sessionPath(botId, sessionId)),

  sites: (botId: string, signal: AbortSignal) =>
    read<BotSite[]>(HOST, `${browserPath(botId)}/sites`, signal),

  addSite: (botId: string, site: string) =>
    send<BotSite>(
      HOST,
      'PUT',
      `${browserPath(botId)}/sites/${encodeURIComponent(site)}`
    ),

  removeSite: (botId: string, site: string) =>
    send(
      HOST,
      'DELETE',
      `${browserPath(botId)}/sites/${encodeURIComponent(site)}`
    ),

  logins: (botId: string, signal: AbortSignal) =>
    read<BotLogin[]>(HOST, `${browserPath(botId)}/logins`, signal),

  revokeLogin: (botId: string, site: string) =>
    send(
      HOST,
      'DELETE',
      `${browserPath(botId)}/logins/${encodeURIComponent(site)}`
    ),
};
