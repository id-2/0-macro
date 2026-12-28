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
  const ledger = page.getByRole('table').last();
  await expect(ledger.getByText('Цена неизвестна').first()).toBeVisible();
  await ledger.getByRole('button', { name: 'Открыть', exact: true }).click();
  await expect(page.getByText('Показан один человек.')).toBeVisible();
});

for (const width of [390, 1280]) {
  test(`adds up spend by person at ${width}px`, async ({ page }) => {
    await openConsole(page, 'spend', width);
    const people = page.getByRole('region', { name: 'Расход по людям' });
    const rows = people.getByRole('row');
    await expect(rows.nth(1)).toContainText('Человек 1');
    await expect(rows.nth(1)).toContainText('1,25 $');
    await expect(rows.nth(1)).toContainText('без цены: 1');
    await expect(rows.nth(2)).toContainText('Остальные люди: 7');
    await expect(rows.nth(3)).toContainText('не связан');
    await expect(rows.nth(3)).toContainText('Цена неизвестна');
    // Every call is in the total, the ones without a person too.
    await expect(rows.last()).toContainText('4,25 $');
    await expect(rows.last()).toContainText('без цены: 3');
    expect(
      await page.evaluate(
        () =>
          document.documentElement.scrollWidth -
          document.documentElement.clientWidth
      )
    ).toBe(0);
  });
}

test('keeps no limit, an inherited limit and a zero limit apart', async ({
  page,
}) => {
  await openConsole(page, 'allocations', 1280);
  await expect(page.getByLabel('Лимит anna')).toHaveValue('');
  await expect(page.getByLabel('Лимит boris')).toHaveValue('45');
  await expect(page.getByLabel('Лимит vera')).toHaveValue('0');
  // Only a personal limit can be given back to the plan.
  await expect(
    page.getByRole('button', { name: 'Вернуть лимит тарифа' })
  ).toHaveCount(1);
});

test('compares an older policy version with the live one', async ({ page }) => {
  await openConsole(page, 'rules', 1280);
  await page.getByRole('button', { name: 'Сравнить с действующей' }).click();
  const difference = page.getByRole('table').filter({ hasText: 'Станет' });
  await expect(difference.getByRole('row')).toHaveCount(3);
  await expect(difference.getByText('Изменено')).toBeVisible();
  await expect(difference.getByText('Убрано')).toBeVisible();
});

for (const width of [390, 1280]) {
  test(`names the next step of a pool at ${width}px`, async ({ page }) => {
    await openConsole(page, 'supply', width);
    const summary = page.getByRole('table', { name: 'Сводка пулов' });
    await expect(summary.getByText('привязано 0 из 1')).toBeVisible();
    await expect(
      summary.getByText('Привяжите источник к маршруту шлюза')
    ).toBeAttached();
    await summary.getByRole('button', { name: 'Основной пул' }).click();
    await expect(
      page.getByRole('button', { name: 'Закрыть редактор' })
    ).toBeVisible();
  });
}

for (const width of [390, 1280]) {
  test(`says what a plan change does before the check at ${width}px`, async ({
    page,
  }) => {
    await openConsole(page, 'plans', width);
    const card = page.getByRole('article', { name: 'Тариф Pro' });
    await expect(card.getByText('не подсчитано')).toBeVisible();
    await card.getByRole('button', { name: 'Изменить Pro' }).click();
    const check = card.getByRole('button', { name: 'Проверить изменения' });
    await expect(check).toBeDisabled();

    await card.getByLabel('Цена помесячно, $ за место').fill('45');
    await expect(card.getByText('тариф снимается с продажи')).toBeVisible();
    await check.scrollIntoViewIfNeeded();
    await expect(check).toBeInViewport();
    await expect(check).toBeEnabled();

    await card.getByLabel('Хранилище на человека, ТБ').fill('0,5');
    await expect(check).toBeDisabled();
  });
}

for (const width of [390, 1280]) {
  test(`edits what everyone starts with at ${width}px`, async ({ page }) => {
    await openConsole(page, 'defaults', width);
    const spaces = page.getByRole('article', { name: 'Пространства в меню' });
    await expect(spaces.getByText('Скрыты: Звонки')).toBeVisible();
    await spaces.getByRole('button', { name: /^Изменить/ }).click();
    const check = spaces.getByRole('button', { name: 'Проверить изменения' });
    await expect(check).toBeDisabled();
    await spaces.getByRole('checkbox', { name: 'Почта' }).uncheck();
    await check.scrollIntoViewIfNeeded();
    await expect(check).toBeInViewport();
    await expect(check).toBeEnabled();

    // An install count that was not made is said to be unknown.
    const plugins = page.getByRole('article', { name: 'Плагины' });
    await plugins.getByRole('button', { name: /^Изменить/ }).click();
    await expect(
      plugins.getByText('число установок не подсчитано')
    ).toBeVisible();
  });
}

test('keeps the open tab and the revoke action on a phone screen', async ({
  page,
}) => {
  await openConsole(page, 'admins', 390);
  await expect(
    page
      .getByRole('tablist', { name: 'Разделы владельца' })
      .getByRole('tab', { selected: true })
  ).toBeInViewport({ ratio: 1 });
  const revoke = page.getByRole('button', { name: 'Отозвать' }).last();
  await revoke.scrollIntoViewIfNeeded();
  await expect(revoke).toBeInViewport({ ratio: 1 });
  await openConsole(page, 'spend', 390);
  await expect(page.getByText('7,25 $')).toBeVisible();
  await expect(
    page
      .getByRole('tablist', { name: 'Разделы владельца' })
      .getByRole('tab', { selected: true })
  ).toBeInViewport({ ratio: 1 });
});

test('chooses a plan from the keyboard without leaving the person', async ({
  page,
}) => {
  await openConsole(page, 'people', 1280);
  const person = page
    .getByRole('listbox', { name: 'Люди' })
    .getByRole('option', { name: /Человек 2/ });
  await person.click();
  const plan = page.getByRole('button', { name: /^Тариф / });
  const before = await plan.textContent();
  await plan.focus();
  await page.keyboard.press('ArrowDown');
  await expect(page.getByRole('listbox', { name: /^Тариф/ })).toBeVisible();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(plan).toBeFocused();
  await expect(plan).not.toHaveText(before ?? '');
  // Left and right step through the options of a closed list.
  await page.keyboard.press('ArrowLeft');
  await expect(plan).toHaveText(before ?? '');
  await expect(person).toHaveAttribute('aria-selected', 'true');
});
