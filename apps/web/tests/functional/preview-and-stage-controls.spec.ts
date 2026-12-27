import { expect, type Locator, type Page, test } from '@playwright/test';

const fixture = '/tests/functional/preview-and-stage-controls/index.html';

async function open(page: Page, query = '') {
  await page.routeWebSocket('**', (socket) => socket.close());
  await page.route('https://**', (route) => route.abort());
  await page.goto(`${fixture}${query}`);
}

/** The menu ignores a pointer at rest, so this one arrives and moves. */
async function pointAt(page: Page, target: Locator) {
  const box = await target.boundingBox();
  if (!box) throw new Error('The row to point at is not on the page');
  await page.mouse.move(box.x + 20, box.y + 8);
  await page.mouse.move(box.x + 60, box.y + 12, { steps: 4 });
}

test('pointing at a create row previews it and leaves the choice alone', async ({
  page,
}) => {
  await open(page);
  const menu = page.getByTestId('create');
  const chat = menu.getByRole('option', { name: /Chat with agent/ });
  await pointAt(page, chat);

  await expect(menu.getByRole('heading')).toHaveText('Chat with agent');
  await expect(
    menu.getByText('Preview. Click the row to create it.')
  ).toBeVisible();
  await expect(menu.getByRole('option', { name: /Document/ })).toHaveAttribute(
    'aria-selected',
    'true'
  );

  await menu.getByRole('button', { name: 'Create Document' }).click();
  await expect(menu.getByTestId('created')).toHaveText('Document');
  await expect(menu.getByRole('heading')).toHaveText('Document');

  await chat.click();
  await expect(menu.getByTestId('created')).toHaveText('Chat with agent');
});

test('a selection made while a create row is previewed takes the panel', async ({
  page,
}) => {
  await open(page);
  const menu = page.getByTestId('create');
  await pointAt(page, menu.getByRole('option', { name: /Chat with agent/ }));
  await menu
    .getByRole('button', { name: 'Select Task' })
    .dispatchEvent('click');

  await expect(menu.getByRole('heading')).toHaveText('Task');
  await expect(menu.getByRole('button', { name: 'Create Task' })).toBeVisible();
});

test('a stage button scrolls to its column and keeps focus as counts change', async ({
  page,
}) => {
  await open(page);
  const board = page.getByTestId('board');
  const merged = board.getByRole('button', { name: /Merged/ });
  await merged.focus();
  await page.keyboard.press('Enter');
  await expect(
    board.getByText('Merged', { exact: true }).last()
  ).toBeInViewport();

  await page.keyboard.press('F9');
  await expect(merged).toHaveAccessibleName(/2/);
  await expect(merged).toBeFocused();
});

test('Mark done shows on hover or highlight and does not open the row', async ({
  page,
}) => {
  await open(page);
  const row = page.getByTestId('row');
  const done = row.getByRole('button', { name: 'Mark done' });
  await expect(done).toBeHidden();
  await row.getByText('Run stopped with an error').hover();
  await done.click();
  await expect(page.getByTestId('row-result')).toHaveText('done 1, opened 0');

  await open(page, '?highlighted');
  await expect(done).toBeVisible();
});

test.describe('on a phone', () => {
  test.use({
    viewport: { width: 390, height: 844 },
    hasTouch: true,
    isMobile: true,
  });

  test('Mark done stays beside the time and nothing overflows', async ({
    page,
  }) => {
    await open(page, '?lang=ru');
    const row = page.getByTestId('row');
    await expect(row.getByRole('button')).toBeVisible();
    await expect(row.getByText('5m')).toBeVisible();
    const overflow = await page.evaluate(
      () => (document.querySelector('main')?.scrollWidth ?? 0) - innerWidth
    );
    expect(overflow).toBeLessThanOrEqual(0);
  });
});
