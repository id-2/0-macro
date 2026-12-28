import { expect, test } from '@playwright/test';

test.use({
  hasTouch: true,
  isMobile: true,
  viewport: { width: 390, height: 844 },
});

test('opens a pane that was ready before the app around it', async ({
  page,
}) => {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.goto('/tests/functional/shell-chrome/index.html');
  await expect(page.getByRole('heading', { name: 'Pane' })).toBeVisible();
  await expect(page.locator('[data-mobile-top-edge-fade]')).toBeAttached();
  expect(errors).toEqual([]);
});
