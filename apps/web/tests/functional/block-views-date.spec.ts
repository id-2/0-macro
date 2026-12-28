import { expect, type Page, test } from '@playwright/test';

// The performance fixture: 1,000 blocks with a date each. Block 905 is due on the
// 10th of this month and ends on the 13th.
const NAME = 'Block 905 with a line of ordinary text';

/** A day of this month as the views write it. */
function day(date: number, options: Intl.DateTimeFormatOptions) {
  const now = new Date();
  return new Date(
    Date.UTC(now.getFullYear(), now.getMonth(), date)
  ).toLocaleDateString('en-US', { ...options, timeZone: 'UTC' });
}

async function show(page: Page, layout: string) {
  await page
    .getByRole('radiogroup', { name: 'View layout' })
    .locator(`input[value="${layout}"]`)
    .evaluate((input: HTMLInputElement) => input.click());
  await expect(page.getByTestId('layout')).toHaveText(layout);
  await expect(page.getByRole('button', { name: NAME })).toBeVisible();
}

test('a date changed in the calendar shows in every view that shows dates', async ({
  page,
}) => {
  // The app defaults to Russian independently of the browser locale.
  await page.addInitScript(() => {
    localStorage.setItem('interface-language-v1', 'en');
  });
  await page.routeWebSocket('**', (socket) => socket.close());
  await page.route('https://**/*', (route) => route.abort());
  await page.route('**/__macro_dev/**', (route) => route.abort());
  await page.goto('/tests/functional/block-views-performance/index.html');
  await page.getByRole('searchbox').fill('Block 905');

  const view = page.getByTestId('view');
  const short = (date: number) => day(date, {});
  await show(page, 'table');
  await expect(view).toContainText(short(10));
  await expect(view).not.toContainText(short(11));

  await show(page, 'calendar');
  await page
    .locator('[draggable="true"]')
    .filter({ has: page.getByRole('button', { name: NAME }) })
    .dispatchEvent('dragstart');
  const target = page.getByRole('region', {
    name: day(11, { dateStyle: 'full' }),
  });
  await target.dispatchEvent('dragover');
  await target.dispatchEvent('drop');
  await expect(target.getByRole('button', { name: NAME })).toBeVisible();

  for (const layout of ['table', 'gallery', 'kanban', 'board']) {
    await show(page, layout);
    await expect(view, layout).toContainText(short(11));
    await expect(view, layout).not.toContainText(short(10));
  }
  await show(page, 'timeline');
  const medium = (date: number) => day(date, { dateStyle: 'medium' });
  await expect(view).toContainText(`${medium(11)} – ${medium(13)}`);
});
