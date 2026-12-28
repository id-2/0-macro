import { expect, type Page, test } from '@playwright/test';
import type { ApplicableHomeLayouts } from '../../src/lib/service-clients/service-auth/generated/schemas';

const FIXTURE = '/tests/functional/home-dashboard/index.html';

async function openHome(
  page: Page,
  width = 1280,
  server: ApplicableHomeLayouts = { canEditTeam: false }
) {
  await page.setViewportSize({ width, height: 900 });
  await page.addInitScript(() => {
    localStorage.setItem('interface-language-v1', 'ru');
  });
  await page.route('https://**', (route) => route.abort());
  await page.route('**/home-layout', (route) => {
    const request = route.request();
    if (request.method() === 'GET') return route.fulfill({ json: server });
    const owner = request.url().includes('/team/') ? 'team' : 'personal';
    if (request.method() === 'DELETE') {
      server[owner] = undefined;
      return route.fulfill({ status: 204 });
    }
    server[owner] = request.postDataJSON();
    return route.fulfill({ json: server[owner] });
  });
  await page.goto(FIXTURE);
  await expect(page.getByTestId('home-bento-view')).toBeVisible();
}

const order = (page: Page) =>
  page
    .locator('[data-testid^="bento-slot-"]')
    .evaluateAll((slots) =>
      slots.map((slot) => slot.getAttribute('data-testid')?.slice(11))
    );

const customize = (page: Page) =>
  page.getByRole('button', { name: 'Настроить', exact: true });

test('moves a widget from the keyboard, keeps focus on it and saves', async ({
  page,
}) => {
  await openHome(page);
  await customize(page).click();

  const later = page.getByRole('button', {
    name: 'Переместить позже: Спросить Rox',
  });
  await later.focus();
  await page.keyboard.press('Enter');
  await expect
    .poll(async () => (await order(page)).slice(0, 3))
    .toEqual(['mac-status', 'recent-sessions', 'ask-rox']);
  await expect(later).toBeFocused();
  await expect(page.getByText('Спросить Rox: место 3 из 9')).toBeAttached();

  await page.getByRole('button', { name: 'Готово' }).click();
  await expect(customize(page)).toBeFocused();
  // A browser that has never seen the arrangement gets it from the server.
  await page.evaluate(() => localStorage.clear());
  await page.reload();
  await expect
    .poll(async () => (await order(page)).slice(0, 3))
    .toEqual(['mac-status', 'recent-sessions', 'ask-rox']);
});

test('moves a widget by dragging it onto another', async ({ page }) => {
  await openHome(page);
  await customize(page).click();
  // The page scrolls so that both cards are on screen for the drag.
  await page.setViewportSize({ width: 1280, height: 1600 });
  await page
    .getByTestId('bento-slot-team-chats')
    .dragTo(page.getByTestId('bento-slot-recent-sessions'), {
      sourcePosition: { x: 16, y: 16 },
    });
  await expect
    .poll(async () => (await order(page)).slice(0, 4))
    .toEqual(['mac-status', 'ask-rox', 'team-chats', 'recent-sessions']);
});

test('changes a width and drops the change on cancel', async ({ page }) => {
  await openHome(page);
  const slot = page.getByTestId('bento-slot-ask-rox');
  const width = async () => (await slot.boundingBox())?.width ?? 0;
  const before = await width();

  await customize(page).click();
  await slot.getByRole('button', { name: 'Вся ширина' }).click();
  await expect.poll(width).toBeGreaterThan(before * 1.3);

  await page.getByRole('button', { name: 'Отмена' }).click();
  await expect.poll(width).toBe(before);
  await expect(customize(page)).toBeFocused();
});

test('sets the team layout and goes on following it', async ({ page }) => {
  const server: ApplicableHomeLayouts = { canEditTeam: true };
  await openHome(page, 1280, server);
  await customize(page).click();
  await expect(page.getByText('Сейчас у вас стандартная')).toBeVisible();
  await page
    .getByRole('checkbox', { name: 'Мои задачи' })
    .first()
    .press('Space');
  await page
    .getByRole('button', { name: 'Сделать раскладкой команды' })
    .click();
  await expect(page.getByText('Сейчас у вас раскладка команды')).toBeVisible();

  await page.getByRole('button', { name: 'Готово' }).click();
  await expect(customize(page)).toBeVisible();
  await expect(page.getByTestId('bento-slot-my-tasks')).toHaveCount(0);
  expect(server.team).toBeDefined();
  expect(server.personal).toBeUndefined();
});

test('explains an indicator on keyboard focus', async ({ page }) => {
  await openHome(page);
  const roxd = page.getByRole('button', { name: /^ROXD: На связи, 42 мс/ });
  await page.keyboard.press('Tab');
  await expect(async () => {
    await page.keyboard.press('Tab');
    await expect(roxd).toBeFocused({ timeout: 100 });
  }).toPass();
  await expect(page.getByText('Рабочий компьютер')).toBeVisible();
  await expect(page.getByText('Ваш компьютер. На связи')).toBeVisible();
});

test('fits a phone without sideways scrolling', async ({ page }) => {
  await openHome(page, 390);
  await customize(page).click();
  const overflow = await page
    .getByRole('main')
    .evaluate((main) => main.scrollWidth - main.clientWidth);
  expect(overflow).toBe(0);
});

test('adds the feed from setup and shows its posts', async ({ page }) => {
  await openHome(page);
  await expect(page.getByTestId('feed-widget')).toHaveCount(0);
  await customize(page).click();
  await page.getByRole('checkbox', { name: 'Лента' }).first().press('Space');
  await page.getByRole('button', { name: 'Готово' }).click();
  await expect(
    page.getByTestId('feed-widget').getByText('Что нового на Главной')
  ).toBeVisible();
});

test('adds the team online widget from setup', async ({ page }) => {
  await openHome(page, 390);
  await expect(page.getByTestId('team-online-widget')).toHaveCount(0);
  await customize(page).click();
  await page
    .getByRole('checkbox', { name: 'Команда онлайн' })
    .first()
    .press('Space');
  await page.getByRole('button', { name: 'Готово' }).click();
  const widget = page.getByTestId('team-online-widget');
  await expect(widget.getByText('В сети')).toBeVisible();
  await expect(widget.getByText('Второй участник')).toBeVisible();
});
