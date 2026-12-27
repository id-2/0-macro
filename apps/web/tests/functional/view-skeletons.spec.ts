import { expect, test } from '@playwright/test';

const FIXTURE = '/tests/functional/view-skeletons/index.html';

// A route shows its skeleton outside the view, so a slot without its own
// ViewShell.Root throws there and takes the whole app down.
for (const view of ['kb', 'skills']) {
  test(`${view} draws its frame before its code arrives`, async ({ page }) => {
    const crashes: string[] = [];
    page.on('pageerror', (error) => crashes.push(error.message));
    await page.routeWebSocket('**', (socket) => socket.close());
    await page.route('https://**', (route) => route.abort());

    await page.goto(`${FIXTURE}?view=${view}`);

    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    await expect(page.getByRole('main')).toBeVisible();
    expect(crashes).toEqual([]);
  });
}
