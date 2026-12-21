import type { AgentWithHarnessId } from '@queries/agents/agents';
import type { CatalogItemDto } from '@queries/extensions/types';
import type { ExtensionBotTemplateCard } from '@service-storage/generated/schemas/extensionBotTemplateCard';
import { describe, expect, it } from 'vitest';
import { isOwnBot, toTemplateBots, toTemplates } from './bots';

type Row = CatalogItemDto & { bot?: ExtensionBotTemplateCard };

const row = (over: Partial<Row>): Row => ({
  packageId: 'rox.bots.x',
  nameKey: 'card_name',
  summaryKey: 'card_summary',
  publisher: 'rox',
  latestVersion: '1.0.0',
  categories: ['mail'],
  installedVersion: null,
  compatibility: { ok: true, code: null },
  revoked: false,
  ...over,
});
const bot: ExtensionBotTemplateCard = {
  name: { en: 'Name', ru: 'Имя' },
  description: { en: 'What', ru: 'Что' },
  avatar: 'data:image/png;base64,AA==',
};

describe('toTemplates', () => {
  it('takes bot templates and leaves packages and revoked ones', () => {
    const templates = toTemplates([
      row({ packageId: 'rox.package' }),
      row({ packageId: 'rox.bots.revoked', bot, revoked: true }),
      row({ packageId: 'rox.bots.good', bot, categories: ['unheard-of'] }),
    ]);
    expect(templates).toEqual([
      {
        id: 'rox.bots.good',
        version: '1.0.0',
        name: { en: 'Name', ru: 'Имя' },
        description: { en: 'What', ru: 'Что' },
        avatar: bot.avatar,
        category: 'other',
      },
    ]);
  });
});

describe('toTemplateBots', () => {
  it('shows the new text of instructions and of an automation', () => {
    const offer = { added: false, changedByOwner: false, preselected: true };
    const [mapped] = toTemplateBots([
      {
        botId: 'b1',
        templateId: 'rox.bots.x',
        version: '1.0.0',
        withdrawn: false,
        update: {
          version: '1.1.0',
          parts: [
            { ...offer, part: { kind: 'instructions' }, instructions: 'Do' },
            {
              ...offer,
              part: { kind: 'automation', id: 'a' },
              automation: { name: 'Daily', prompt: 'Report' },
            },
          ],
        },
      },
    ]);
    expect(
      mapped?.update?.parts.map(({ text, automationName }) => [
        text,
        automationName,
      ])
    ).toEqual([
      ['Do', undefined],
      ['Report', 'Daily'],
    ]);
  });
});

describe('isOwnBot', () => {
  const agent = (personal: boolean, userId: string) =>
    ({
      personal,
      bot: { id: 'b', owner: { type: 'user', user_id: userId } },
    }) as AgentWithHarnessId;

  it('counts only personal bots of the person', () => {
    expect(isOwnBot(agent(true, 'me'), 'me')).toBe(true);
    expect(isOwnBot(agent(false, 'me'), 'me')).toBe(false);
    expect(isOwnBot(agent(true, 'other'), 'me')).toBe(false);
  });
});
