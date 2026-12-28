import { expect, type Locator, type Page, test } from '@playwright/test';

const QUOTE_ID = '019a0000-0000-7000-8000-000000000031';
const NOTE_ID = '019a0000-0000-7000-8000-000000000021';
const BOARDS_URL = '/tests/kb/kb.html?boards';

/** The one document behind every card, as the server answers for it by id. */
async function serveQuote(page: Page) {
  const quote = { name: 'Quote about ranking' };
  await page.route('**/soup/graphql', async (route) => {
    const body = route.request().postData() ?? '';
    const items = body.includes(QUOTE_ID)
      ? [
          {
            __typename: 'GraphqlSoupDocument',
            id: QUOTE_ID,
            displayName: quote.name,
            documentName: quote.name,
            appearance: null,
            fileType: 'md',
            subType: null,
            properties: [],
            taskDependencies: null,
            viewerPermission: {
              __typename: 'GraphqlAccessLevelPermission',
              accessLevel: 'OWNER',
            },
          },
        ]
      : [];
    await route.fulfill({
      json: {
        data: {
          user: {
            __typename: 'GraphqlUser',
            id: 'kb-user',
            soup: { __typename: 'SoupConnection', items },
          },
        },
      },
    });
  });
  return quote;
}

async function pickType(page: Page, type: string) {
  await page.getByTestId('kb-type-filter').click();
  await page.getByTestId(`kb-type-${type}`).click();
}

test('the type filter narrows the list and can be undone', async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  await page.goto(BOARDS_URL);
  const quote = page.getByTestId(`kb-record-row-${QUOTE_ID}`);
  await expect(quote).toBeVisible({ timeout: 60_000 });

  await pickType(page, 'document');
  await expect(quote).toBeHidden();
  await page.getByRole('button', { name: 'Show all types' }).click();
  await expect(quote).toBeVisible();

  await pickType(page, 'quote');
  await expect(quote).toBeVisible();
});

test('a stored file offers no document actions', async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  await page.goto(`${BOARDS_URL}&record=${NOTE_ID}`);
  await expect(page.getByTestId('kb-inspector-title')).toBeVisible({
    timeout: 60_000,
  });
  await expect(page.getByTestId('kb-add-to-board')).toHaveCount(0);
});

test('one quote card on three boards is one document', async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 1000 });
  const quote = await serveQuote(page);
  await page.goto(`${BOARDS_URL}&record=${QUOTE_ID}`);
  const add = page.getByTestId('kb-add-to-board');
  await expect(add).toBeVisible({ timeout: 60_000 });

  await page.getByTestId('kb-open-document').click();
  await expect(page.locator('body')).toHaveAttribute('data-opened', QUOTE_ID);

  const boards = ['board-1', 'board-2', 'board-3'];
  for (const board of boards) {
    await page.getByRole('button', { name: `Use ${board}` }).click();
    await add.click();
    await expect(
      page.getByTestId(board).getByText('Quote about ranking')
    ).toBeVisible({ timeout: 60_000 });
  }

  // Board 2 holds something far from the origin, and is fitted as it opens.
  const box = async (locator: Locator) => {
    const rect = await locator.boundingBox();
    if (!rect) throw new Error('not on the page');
    return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 };
  };
  const board = await box(page.getByTestId('board-2'));
  const card = await box(
    page.getByTestId('board-2').getByText('Quote about ranking')
  );
  expect(Math.abs(card.x - board.x)).toBeLessThan(200);
  expect(Math.abs(card.y - board.y)).toBeLessThan(80);

  // The document changes once, on the server; no board is touched.
  quote.name = 'Edited quote';
  await page.getByRole('button', { name: 'Refresh document' }).click();
  for (const board of boards)
    await expect(page.getByTestId(board).getByText('Edited quote')).toHaveCount(
      1
    );

  // The board is open already: a second card goes beside the first.
  await add.click();
  await expect(
    page.getByTestId('board-3').getByText('Edited quote')
  ).toHaveCount(2);
});
