import { expect, type Page, test } from '@playwright/test';

const item = (page: Page, id: string) =>
  page.locator(`[data-sidebar-next-item="${id}"]`);

async function open(page: Page, params: Record<string, string> = {}) {
  await page.goto(
    `/tests/functional/app-navigation/index.html?${new URLSearchParams(params)}`
  );
  await expect(item(page, 'home')).toBeVisible();
}

for (const lang of ['ru', 'en'])
  for (const density of ['A', 'B', 'C', 'D'])
    test(`shows whole captions in density ${density}, ${lang}`, async ({
      page,
    }) => {
      // Tall enough for every destination to be on the rail.
      await page.setViewportSize({ width: 1280, height: 1600 });
      await open(page, { density, lang });
      await expect(item(page, 'external')).toBeVisible();
      const cut = await page
        .locator('[data-ui="sidebar-rail"] li button > span[aria-hidden]')
        .evaluateAll((captions) =>
          captions
            .filter((caption) => caption.scrollWidth > caption.clientWidth)
            .map((caption) => caption.textContent)
        );
      expect(cut).toEqual([]);
    });

test('leads with the mark and ends with settings above the account', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await open(page);
  const top = async (selector: string) =>
    (await page.locator(selector).boundingBox())!.y;
  const order = [
    await top('[data-sidebar-next-item="brand"]'),
    await top('[data-sidebar-next-create]'),
    await top('[data-sidebar-next-search]'),
    await top('[data-sidebar-next-item="home"]'),
    await top('[data-sidebar-next-item="help"]'),
    await top('[data-sidebar-next-item="settings"]'),
    await top('[data-sidebar-next-item="account"]'),
  ];
  expect(order).toEqual([...order].sort((a, b) => a - b));
});

test('keeps full-size targets around the smaller glyphs', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await open(page);
  for (const id of ['brand', 'help', 'settings', 'account']) {
    const box = (await item(page, id).boundingBox())!;
    expect(box.width).toBeGreaterThanOrEqual(40);
    expect(box.height).toBeGreaterThanOrEqual(40);
  }
});

test('opens Home from the mark', async ({ page }) => {
  await open(page);
  await item(page, 'documents').click();
  await expect(item(page, 'documents')).toHaveAttribute('aria-current', 'page');
  await item(page, 'brand').click();
  await expect(item(page, 'home')).toHaveAttribute('aria-current', 'page');
});

test('never cuts a destination in half in a low window', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 620 });
  await open(page);
  const overflow = await page
    .locator('[data-ui="sidebar-rail"] nav')
    .evaluate((nav) => nav.scrollHeight - nav.clientHeight);
  expect(overflow).toBeLessThanOrEqual(0);
  await item(page, 'more').click();
  await expect(page.getByRole('menuitem', { name: 'Контакты' })).toBeVisible();
});

test('keeps help, settings and the account on the top bar', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 700 });
  await open(page, { position: 'top' });
  for (const id of ['brand', 'help', 'settings', 'account'])
    await expect(item(page, id)).toBeInViewport({ ratio: 1 });
});

for (const density of ['A', 'B', 'C', 'D', 'E'])
  for (const position of ['left', 'top'])
    test(`opens with the navigation ${position} in density ${density}`, async ({
      page,
    }) => {
      const errors: string[] = [];
      page.on('pageerror', (error) => errors.push(error.message));
      await page.setViewportSize({ width: 1280, height: 900 });
      await open(page, { position, density });
      await expect(page.locator('[data-ui="top-nav-bar"]')).toHaveCount(
        position === 'top' ? 1 : 0
      );
      await item(page, 'documents').click();
      await expect(item(page, 'documents')).toHaveAttribute(
        'aria-current',
        'page'
      );
      expect(errors).toEqual([]);
    });

test('shows the rail when the top bar breaks', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await open(page, { position: 'top', broken: '' });
  await expect(page.locator('[data-ui="sidebar-rail"]')).toBeVisible();
  await expect(item(page, 'settings')).toBeInViewport({ ratio: 1 });
  const content = (await page.locator('main').boundingBox())!;
  expect(content.x).toBeGreaterThan(0);
  expect(content.y).toBe(0);
});
