import { expect, type Page, test } from '@playwright/test';

async function openConsole(page: Page, section: string, width: number) {
  await page.setViewportSize({ width, height: 844 });
  await page.route('https://**', (route) => route.abort());
  await page.goto(
    `/tests/functional/owner-admin/index.html?section=${section}`,
    { waitUntil: 'commit' }
  );
  // The first page of a run also waits for the dev server to build it.
  await expect(
    page.getByRole('tablist', { name: 'Разделы владельца' })
  ).toBeVisible({ timeout: 30_000 });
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

for (const width of [390, 1280]) {
  test(`reaches the whole plan form of a person at ${width}px`, async ({
    page,
  }) => {
    await openConsole(page, 'people', width);
    await page
      .getByRole('listbox', { name: 'Люди' })
      .getByRole('option', { name: /Человек 2/ })
      .click();
    await expect(page.getByText('Дата регистрации')).toBeVisible();
    await expect(page.getByText('Учётная запись создана')).toBeVisible();

    // The person already has a plan on these dates: the form says so and
    // stays shut until the dates are free.
    const check = page.getByRole('button', { name: 'Проверить назначение' });
    await check.scrollIntoViewIfNeeded();
    await expect(check).toBeInViewport();
    await expect(check).toBeDisabled();
    await expect(
      page.getByText('На эти даты тариф уже назначен', { exact: false })
    ).toBeVisible();
    await page.getByLabel('Начало', { exact: true }).fill('2099-01-01T00:00');
    await page.getByRole('button', { name: '30 дней', exact: true }).click();
    await expect(page.getByLabel('Конец', { exact: true })).toHaveValue(
      '2099-01-31T00:00'
    );
    await expect(check).toBeEnabled();
  });
}

test('shows one journal row per change with its steps inside', async ({
  page,
}) => {
  await openConsole(page, 'audit', 1280);
  const journal = page.getByRole('region', { name: 'Журнал' });
  const change = journal.getByRole('group').filter({ hasText: 'Применено' });
  await expect(change).toHaveCount(1);
  await change.locator('summary').first().click();
  await expect(change.getByRole('row')).toHaveCount(5);
});

test('opens the person behind a spend row', async ({ page }) => {
  await openConsole(page, 'spend', 1280);
  await expect(page.getByText('Цена неизвестна').first()).toBeVisible();
  await page.getByRole('button', { name: 'Открыть', exact: true }).click();
  await expect(page.getByText('Показан один человек.')).toBeVisible();
});
