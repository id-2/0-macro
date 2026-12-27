import { expect, type Page, test } from '@playwright/test';

async function openConsole(page: Page, section: string, width: number) {
  await page.setViewportSize({ width, height: 844 });
  await page.route('https://**', (route) => route.abort());
  await page.goto(
    `/tests/functional/owner-admin/index.html?section=${section}`,
    { waitUntil: 'commit' }
  );
}

for (const width of [390, 1280]) {
  test(`reaches the end of the overview at ${width}px`, async ({ page }) => {
    await openConsole(page, 'overview', width);
    const last = page.getByRole('heading', {
      name: 'Мощность и резерв сейчас',
    });
    await expect(last).toBeAttached();
    await last.scrollIntoViewIfNeeded();
    await expect(last).toBeInViewport();
  });

  test(`opens the scenarios behind a service status at ${width}px`, async ({
    page,
  }) => {
    await openConsole(page, 'services', width);
    await page
      .getByRole('listbox', { name: 'Сервисы' })
      .getByRole('option', { name: /^Почта/ })
      .click();
    await expect(
      page.getByRole('heading', { name: 'Отправка почты' })
    ).toBeVisible();
  });
}

test('goes from an overview block to the section behind it', async ({
  page,
}) => {
  await openConsole(page, 'overview', 1280);
  await page.getByRole('button', { name: 'Состояние сервисов' }).click();
  await expect(page.getByRole('listbox', { name: 'Сервисы' })).toBeVisible();
});
