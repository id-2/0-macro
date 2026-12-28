import { expect, type Locator, test } from '@playwright/test';

const FIXTURE = '/tests/functional/shell-chrome/index.html';

test.describe('on a phone', () => {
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
    await page.goto(FIXTURE);
    await expect(page.getByRole('heading', { name: 'Pane' })).toBeVisible();
    await expect(page.locator('[data-mobile-top-edge-fade]')).toBeAttached();
    expect(errors).toEqual([]);
  });
});

test('keeps Send in reach under a notice that stays open', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto(`${FIXTURE}?scene=composer`);
  const notice = page.getByText('Sync stopped.');
  await expect(notice).toBeVisible();
  const send = page.getByRole('button', { name: 'Send' });
  // Playwright clicks only what nothing covers.
  await send.click();
  const raised = await bottomOf(notice);

  // Typing grows the composer without adding or removing anything.
  await page.getByRole('button', { name: 'Write more' }).click();
  await send.click();
  await expect.poll(() => bottomOf(notice)).toBeLessThan(raised);

  // A tab left behind keeps its box but no longer holds the corner.
  await page.getByRole('button', { name: 'Switch tab' }).click();
  await expect.poll(() => bottomOf(notice)).toBeGreaterThan(raised);
  await page.getByRole('button', { name: 'Switch tab' }).click();
  await send.click();
});

async function bottomOf(locator: Locator) {
  const box = await locator.boundingBox();
  if (!box) throw new Error('The notice is not on the page');
  return box.y + box.height;
}
