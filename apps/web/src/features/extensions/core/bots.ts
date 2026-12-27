import { allTexts, pickText } from './localized';
import type { LocalizedText } from './types';

/** A ready-made bot in the catalog. Installing it makes a bot of the person's own. */
export type BotTemplate = {
  id: string;
  version: string;
  name: LocalizedText;
  description: LocalizedText;
  /** Picture as a data URL. */
  avatar: string;
  category: BotCategory;
};

/** One personal bot of the person. */
export type OwnBot = {
  id: string;
  name: string;
  handle: string;
  avatarUrl?: string;
};

/** One part of a bot that a newer template can replace or add. */
export type BotPart =
  | { kind: 'instructions' }
  | { kind: 'skills' }
  | { kind: 'automation'; id: string };

/** Automations of templates that wait for the day a task is due, by template.
 *  The plan names an automation but not what starts it. */
const TASK_DATE_AUTOMATIONS: Readonly<Record<string, readonly string[]>> = {
  'rox.bots.deadline-guard': ['on-due'],
};

/** Whether a template's automation starts on the day a task is due. */
export function waitsForTaskDate(
  templateId: string,
  automationId: string
): boolean {
  return TASK_DATE_AUTOMATIONS[templateId]?.includes(automationId) ?? false;
}

export type BotPartOffer = {
  part: BotPart;
  /** The bot gets something it did not have, rather than a replacement. */
  added: boolean;
  /** The owner changed the part since it was installed. */
  changedByOwner: boolean;
  /** Chosen unless the owner says otherwise; never for a part they changed. */
  preselected: boolean;
  /** Name of the offered automation. */
  automationName?: string;
  /** New instructions, or the new prompt of an automation. */
  text?: string;
};

export type BotUpdateOffer = { version: string; parts: BotPartOffer[] };

/** A bot of the person made from a template. */
export type TemplateBot = {
  botId: string;
  templateId: string;
  /** The catalog no longer offers the template. The bot keeps working. */
  withdrawn: boolean;
  update?: BotUpdateOffer;
};

/** Shelves of the Bots tab, in the order they show. */
export const BOT_CATEGORIES = [
  'mail',
  'calendar',
  'tasks',
  'documents',
  'sales',
  'personal',
  'other',
] as const;
export type BotCategory = (typeof BOT_CATEGORIES)[number];

/** A category this build has no name for goes on the last shelf. */
export function botCategory(id: string | undefined): BotCategory {
  return BOT_CATEGORIES.find((category) => category === id) ?? 'other';
}

export type BotShelf = { category: BotCategory; templates: BotTemplate[] };

/** The templates that match, by category; a category without any is left out. */
export function botShelves(
  templates: readonly BotTemplate[],
  query: string,
  category: BotCategory | undefined
): BotShelf[] {
  const wanted = query.trim().toLocaleLowerCase();
  const matching = templates.filter(
    (template) =>
      !wanted ||
      [...allTexts(template.name), ...allTexts(template.description)].some(
        (text) => text.includes(wanted)
      )
  );
  return BOT_CATEGORIES.filter((id) => !category || id === category)
    .map((id) => ({
      category: id,
      templates: matching.filter((template) => template.category === id),
    }))
    .filter((shelf) => shelf.templates.length > 0);
}

/** A bot of the person made from the catalog, with what shows of it. */
export type InstalledBot = TemplateBot & {
  name: string;
  handle?: string;
  avatarUrl?: string;
};

/** Names come from the bot, which its owner may have renamed, then from its template. */
export function installedBots(
  bots: readonly TemplateBot[],
  own: readonly OwnBot[],
  templates: readonly BotTemplate[],
  language: string
): InstalledBot[] {
  return bots.map((bot) => {
    const saved = own.find(({ id }) => id === bot.botId);
    const template = templates.find(({ id }) => id === bot.templateId);
    return {
      ...bot,
      name:
        saved?.name ??
        (template ? pickText(template.name, language) : bot.templateId),
      handle: saved?.handle,
      avatarUrl: saved?.avatarUrl ?? template?.avatar,
    };
  });
}

export function partKey(part: BotPart): string {
  return part.kind === 'automation' ? `automation:${part.id}` : part.kind;
}

const APP_NAMES: Record<string, string> = {
  github: 'GitHub',
  hubspot: 'HubSpot',
};

/** Brand name of an app: `google_drive` reads "Google Drive". */
export function appName(slug: string): string {
  return (
    APP_NAMES[slug] ??
    slug
      .split(/[_-]/)
      .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
      .join(' ')
  );
}
