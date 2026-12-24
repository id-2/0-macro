import { expect, type Page, test } from '@playwright/test';

const fixture = '/tests/functional/block-views/index.html';

// Wide enough for the layout tabs to show their labels.
test.use({ viewport: { width: 1600, height: 900 } });

async function open(page: Page) {
  // The app defaults to Russian independently of the browser locale.
  await page.addInitScript(() => {
    localStorage.setItem('interface-language-v1', 'en');
  });
  await page.routeWebSocket('**', (socket) => socket.close());
  await page.route('https://**', (route) => route.abort());
  await page.route('**/__macro_dev/**', (route) => route.abort());
  await page.goto(fixture);
}

test('a pivot of many values mounts one page and keeps full totals', async ({
  page,
}) => {
  await open(page);
  await page.getByRole('button', { name: 'Columns by', exact: true }).click();
  await page.getByRole('menuitemradio', { name: 'Code', exact: true }).click();

  const table = page.getByRole('table');
  await expect(table.locator('tbody tr')).toHaveCount(90);
  await expect(table.locator('thead th')).toHaveCount(25);
  await expect(table.locator('tfoot td').last()).toHaveText('400');

  // The last page is short, and its disabled button hands focus over.
  const next = page.getByRole('button', { name: 'Next rows' });
  await next.focus();
  for (let i = 0; i < 4; i++) await page.keyboard.press('Enter');
  await expect(page.getByText('Rows 361–400 of 400')).toBeVisible();
  await expect(next).toBeDisabled();
  await expect(
    page.getByRole('button', { name: 'Previous rows' })
  ).toBeFocused();
  await expect(table.locator('tbody tr')).toHaveCount(40);
  await expect(table.locator('tfoot td').last()).toHaveText('400');
});

test('renaming a calculation keeps it as the pivot columns', async ({
  page,
}) => {
  await open(page);
  await expect(page.getByRole('columnheader', { name: '4' })).toBeVisible();
  await page.getByRole('button', { name: 'Filters and calculations' }).click();
  await page
    .getByRole('textbox', { name: 'Column name', exact: true })
    .fill('Twice');
  await page
    .getByRole('button', { name: 'Apply to view', exact: true })
    .click();
  await expect(page.getByTestId('config')).toContainText(
    '"columns":"calc:Twice"'
  );
  await expect(page.getByRole('columnheader', { name: '4' })).toBeVisible();
});

test('a graph names the blocks each block links to and opens them', async ({
  page,
}) => {
  await open(page);
  await page
    .getByRole('radiogroup', { name: 'View layout' })
    .getByText('Graph of links', { exact: true })
    .click();
  await expect(page.getByText('396 blocks without links')).toBeVisible();
  await expect(page.getByText('Links to: Block 1 and Block 2')).toBeAttached();
  await expect(page.getByText('All documents')).toHaveCount(0);
  await page.getByRole('button', { name: 'Block 3', exact: true }).click();
  await expect(page.getByTestId('opened')).toHaveText('Block 3');
});
