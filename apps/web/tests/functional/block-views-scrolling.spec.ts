import { expect, type Page, test } from '@playwright/test';

// The performance fixture: 1,000 blocks in ten sections and five statuses.
test.use({ viewport: { width: 1200, height: 800 } });

async function open(page: Page, layout: string) {
  // The app defaults to Russian independently of the browser locale.
  await page.addInitScript(() => {
    localStorage.setItem('interface-language-v1', 'en');
  });
  await page.routeWebSocket('**', (socket) => socket.close());
  await page.route('https://**/*', (route) => route.abort());
  await page.route('**/__macro_dev/**', (route) => route.abort());
  await page.goto('/tests/functional/block-views-performance/index.html');
  await page
    .getByRole('radiogroup', { name: 'View layout' })
    .locator(`input[value="${layout}"]`)
    .evaluate((input: HTMLInputElement) => input.click());
  await expect(page.getByTestId('layout')).toHaveText(layout);
}

const block = (page: Page, index: number) =>
  page.getByRole('button', {
    name: `Block ${index} with a line of ordinary text`,
    exact: true,
  });
const drawn = (page: Page) => page.locator('[data-view-source]').count();

/** Scrolls the view that holds the blocks to one of its corners. */
const scrollTo = (page: Page, corner: 'start' | 'bottom' | 'bottom right') =>
  page
    .locator('[data-view-source]')
    .first()
    .evaluate((row, to) => {
      let view = row.parentElement;
      while (view && getComputedStyle(view).overflowY !== 'auto')
        view = view.parentElement;
      if (!view) throw new Error('the blocks do not scroll');
      view.scrollTo({
        top: to.startsWith('bottom') ? view.scrollHeight : 0,
        left: to.endsWith('right') ? view.scrollWidth : 0,
      });
    }, corner);

for (const [layout, last] of [
  ['outline', 999],
  ['timeline', 979],
] as const) {
  test(`${layout} opens with a screenful and grows to the last block`, async ({
    page,
  }) => {
    await open(page, layout);
    await expect(block(page, 0)).toBeVisible();
    expect(await drawn(page)).toBeLessThan(80);
    await expect(async () => {
      await scrollTo(page, 'bottom');
      await expect(block(page, last)).toBeInViewport({ timeout: 100 });
    }).toPass({ intervals: [50] });
    expect(await drawn(page)).toBe(1000);
  });
}

test('a focused block keeps focus and its place while scrolled away', async ({
  page,
}) => {
  await open(page, 'outline');
  await block(page, 3).focus();
  await scrollTo(page, 'bottom');
  await expect(block(page, 60)).toBeAttached();
  await expect(block(page, 3)).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Tab');
  await expect(block(page, 4)).toBeFocused();
});

test('blocks added above leave the last block of a short list focused', async ({
  page,
}) => {
  await open(page, 'outline');
  await page.getByRole('searchbox').fill('Block 90');
  await expect(block(page, 1)).toHaveCount(0);
  await block(page, 909).focus();
  await page
    .getByRole('button', { name: 'Add blocks above' })
    .evaluate((button: HTMLButtonElement) => button.click());
  await expect(
    page.getByRole('button', { name: 'Block 90 added 0', exact: true })
  ).toBeAttached();
  await expect(block(page, 909)).toBeFocused();
});

test('lanes off to the side fill when the view widens', async ({ page }) => {
  await open(page, 'lanes');
  await expect(block(page, 1)).toBeVisible();
  await expect(block(page, 901)).toHaveCount(0);
  await page.setViewportSize({ width: 3200, height: 800 });
  await expect(block(page, 901)).toBeInViewport();
});

test('a lane off to the side fills when reached from far down', async ({
  page,
}) => {
  await open(page, 'lanes');
  await expect(async () => {
    await scrollTo(page, 'bottom');
    await expect(block(page, 99)).toBeInViewport({ timeout: 100 });
  }).toPass({ intervals: [50] });
  await expect(block(page, 999)).toHaveCount(0);
  await scrollTo(page, 'bottom right');
  await expect(block(page, 999)).toBeInViewport();
});

test('a lane left alone by a search shows its blocks', async ({ page }) => {
  await open(page, 'lanes');
  await expect(block(page, 905)).toHaveCount(0);
  await page.getByRole('searchbox').fill('Block 905');
  await expect(block(page, 905)).toBeInViewport();
});

test('a card dragged out of sight lands in another column', async ({
  page,
}) => {
  await open(page, 'kanban');
  const card = page
    .locator('[draggable="true"]')
    .filter({ has: block(page, 5) });
  const ready = page.getByRole('region', { name: 'Ready', exact: true });
  await expect(card).toBeVisible();
  await card.dispatchEvent('dragstart');
  await scrollTo(page, 'bottom');
  await expect(card).toBeAttached();
  await expect(card).not.toBeInViewport();
  await ready.dispatchEvent('dragover');
  await ready.dispatchEvent('drop');
  await scrollTo(page, 'start');
  await expect(ready.getByText('201', { exact: true })).toBeVisible();
  await expect(
    ready.getByRole('button', {
      name: 'Block 5 with a line of ordinary text',
      exact: true,
    })
  ).toBeVisible();
});

test('opening up a calendar day from the keyboard moves on to the new blocks', async ({
  page,
}) => {
  await open(page, 'calendar');
  const day = page
    .locator('section')
    .filter({ has: block(page, 9) })
    .last();
  await expect(block(page, 149)).toHaveCount(0);
  await day.getByRole('button', { name: 'Show more' }).focus();
  await page.keyboard.press('Enter');
  await expect(block(page, 149)).toBeFocused();
  await expect(day.getByRole('button', { name: 'Show more' })).toHaveCount(0);
});
