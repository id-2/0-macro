import { expect, type Page, test } from '@playwright/test';

const fixture = '/tests/functional/block-views/index.html';

// Wide enough for the layout tabs to show their labels.
test.use({ viewport: { width: 1600, height: 900 } });

async function open(page: Page, search = '') {
  // The app defaults to Russian independently of the browser locale.
  await page.addInitScript(() => {
    localStorage.setItem('interface-language-v1', 'en');
  });
  await page.routeWebSocket('**', (socket) => socket.close());
  await page.route('https://**', (route) => route.abort());
  await page.route('**/__macro_dev/**', (route) => route.abort());
  await page.goto(fixture + search);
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
  // Blocks without a location cannot be placed on a map.
  await expect(page.getByText('Map', { exact: true })).toHaveCount(0);
  await expect(page.getByText('Links to: Block 1 and Block 2')).toBeAttached();
  await expect(page.getByText('All documents')).toHaveCount(0);
  await page.getByRole('button', { name: 'Block 3', exact: true }).click();
  await expect(page.getByTestId('opened')).toHaveText('Block 3');
});

test('a link opens its saved view, and an embed of the view follows it', async ({
  page,
  context,
}) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await open(page, '?saved');
  const panel = page.getByTestId('panel');
  const embed = page.getByTestId('embed');

  await expect(
    panel.getByRole('button', { name: 'Shopping', exact: true })
  ).toHaveAttribute('aria-pressed', 'true');
  for (const view of [panel, embed]) {
    await expect(view.getByText('Buy milk')).toBeVisible();
    await expect(view.getByText('Call the bank')).toHaveCount(0);
  }
  // The embed offers no controls that would change the view.
  await expect(embed.getByRole('searchbox')).toHaveCount(0);

  await panel.getByRole('button', { name: 'Copy link', exact: true }).click();
  const link = await page.evaluate(() => navigator.clipboard.readText());
  const url = new URL(link);
  expect(url.pathname).toBe('/app/md/doc');
  expect(url.searchParams.get('block_view')).toBe('doc/Shopping');

  await page.getByRole('button', { name: 'Save another search' }).click();
  for (const view of [panel, embed]) {
    await expect(view.getByText('Call the bank')).toBeVisible();
    await expect(view.getByText('Buy milk')).toHaveCount(0);
  }

  await page.getByRole('button', { name: 'Follow an old link' }).click();
  await expect(
    panel.getByText('This document has no saved view named “Gone”.')
  ).toBeVisible();
});

test('a map groups near blocks, opens them up and shows their cards', async ({
  page,
}) => {
  await open(page, '?map');
  // The background is out of reach here; the blocks still have their places.
  await expect(
    page.getByText('The map background did not load.')
  ).toBeVisible();
  await expect(page.getByText('Without a location: 1')).toBeVisible();

  await page.route('https://tiles.openfreemap.org/styles/**', (route) =>
    route.fulfill({
      json: {
        version: 8,
        sources: {
          land: {
            type: 'geojson',
            attribution: 'Map credit',
            data: { type: 'Point', coordinates: [2.3, 48.8] },
          },
        },
        layers: [{ id: 'land', type: 'circle', source: 'land' }],
      },
    })
  );
  await page.reload();
  await expect(page.getByText('Map credit')).toBeVisible();
  await expect(page.getByText('The map background did not load.')).toHaveCount(
    0
  );

  // Blocks at one point cannot be told apart by zooming in.
  await page.getByRole('button', { name: '2 blocks here' }).click();
  await expect(page.getByText('Kremlin', { exact: true })).toBeVisible();
  await expect(page.getByText('Kremlin tour', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Close', exact: true }).click();

  await page.getByRole('button', { name: '3 blocks here' }).click();
  await expect(page.getByRole('button', { name: 'Tower' })).toBeVisible();
  await page.getByRole('button', { name: 'Louvre' }).click();
  await page.getByRole('button', { name: 'Louvre' }).last().click();
  await expect(page.getByTestId('opened')).toHaveText('Louvre');
});
