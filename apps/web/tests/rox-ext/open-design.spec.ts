/**
 * Open Design in the chat (#171): ask the agent for a presentation, pick a
 * template in the gallery card, the deck opens in the editor beside the
 * chat, the agent changes its text with read-deck / edit-deck, and the
 * change survives a reload and a reopen from the chat card.
 *
 * Needs the full local stack with a working agent model and the signed
 * catalog entry for `rox.open-design` (its server tools register only from
 * the catalog), so it runs only with `ROX_E2E_OPEN_DESIGN=true`:
 *
 *   ROX_E2E_OPEN_DESIGN=true bunx playwright test -c tests/rox-ext/playwright.config.ts open-design
 *
 * `ROX_AGENT_CHAT_PATH` is the app path of a new agent chat (default `/agents`).
 */
import { expect, type Page, test } from '@playwright/test';
import {
  loadStackEnv,
  openPersonaSession,
  writeEvidence,
} from './helpers/rox-ext-harness';

const env = loadStackEnv();
const chatPath = process.env.ROX_AGENT_CHAT_PATH ?? '/agents';
const NEW_TITLE = 'Итоги квартала E2E';

async function sendToAgent(page: Page, text: string): Promise<void> {
  const input = page.locator('[contenteditable="true"]').last();
  await input.click();
  await page.keyboard.type(text);
  await page.keyboard.press('Enter');
}

/** The text of the slides in the editor's frame. */
function deckFrame(page: Page) {
  return page
    .getByTestId('open-design-deck')
    .frameLocator('iframe')
    .locator('body');
}

test.describe('Open Design deck from the chat', () => {
  test.skip(
    process.env.ROX_E2E_OPEN_DESIGN !== 'true',
    'needs a running agent model and the signed rox.open-design catalog entry'
  );

  test('gallery → editor → agent edit → reload → reopen', async ({
    browser,
  }) => {
    test.setTimeout(300_000);
    const ada = await openPersonaSession(browser, env, 'ada', {
      blockExternal: true,
    });
    const { page } = ada;
    try {
      await page.goto(`/app${chatPath}`, { waitUntil: 'domcontentloaded' });
      await sendToAgent(
        page,
        'Сделай презентацию о результатах квартала. Шаблон я выберу сам.'
      );

      // The gallery card: preview a template, then use it.
      const picker = page.getByTestId('open-design-picker');
      await expect(picker).toBeVisible({ timeout: 120_000 });
      const gallery = picker.getByTestId('open-design-gallery');
      await gallery.getByRole('button').first().click();
      await gallery
        .getByRole('button', { name: /Использовать шаблон|Use template/ })
        .click();

      // The deck card creates the deck and opens the editor beside the chat.
      const card = page.getByTestId('open-design-deck-card');
      await expect(card).toBeVisible({ timeout: 120_000 });
      await expect(page.getByTestId('open-design-deck')).toBeVisible({
        timeout: 60_000,
      });

      // The agent got the deck's id from the card; it edits the title text.
      await sendToAgent(
        page,
        `Замени заголовок первого слайда на «${NEW_TITLE}» в этой презентации.`
      );
      // An open editor shows the agent's version after it reloads.
      await expect
        .poll(
          async () => {
            await page.reload({ waitUntil: 'domcontentloaded' });
            return (
              (await deckFrame(page)
                .textContent({ timeout: 30_000 })
                .catch(() => '')) ?? ''
            );
          },
          { timeout: 180_000, intervals: [10_000] }
        )
        .toContain(NEW_TITLE);

      // Reopen from the chat card: the same deck with the change.
      await card
        .getByRole('button', { name: /Открыть редактор|Open editor/ })
        .click();
      await expect(deckFrame(page)).toContainText(NEW_TITLE, {
        timeout: 60_000,
      });
      writeEvidence(env, 'open-design/flow.json', {
        headSha: env.headSha,
        url: page.url(),
        title: NEW_TITLE,
      });
    } finally {
      await ada.context.close();
    }
  });
});
