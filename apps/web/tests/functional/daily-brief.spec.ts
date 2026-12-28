import { expect, type Page, test } from '@playwright/test';
import type { BriefState } from '../../src/features/daily-brief/core/schedule';

type Server = {
  state?: BriefState;
  refuseSaves?: boolean;
  /** The days the page asked for. */
  claimed?: string[];
};

const chosen = (hiddenSources: string[] = []): BriefState => ({
  settings: { enabled: true, showAt: 540, hiddenSources },
});

async function openBrief(
  page: Page,
  scenario: 'filled' | 'empty' | 'failed' | 'partly_failed' | 'gaps',
  server: Server = { state: chosen() }
) {
  await page.addInitScript(() => {
    localStorage.setItem('interface-language-v1', 'ru');
  });
  await page.route('https://**', (route) => route.abort());
  await page.route('**/user/daily-brief/shown', (route) => {
    server.claimed = [
      ...(server.claimed ?? []),
      route.request().postDataJSON().day,
    ];
    return route.fulfill({ json: { claimed: true } });
  });
  await page.route('**/user/daily-brief', (route) => {
    if (route.request().method() === 'GET') {
      return server.state
        ? route.fulfill({ json: server.state })
        : route.fulfill({ status: 500, json: {} });
    }
    if (server.refuseSaves) return route.fulfill({ status: 500, json: {} });
    server.state = { settings: route.request().postDataJSON() };
    return route.fulfill({ json: server.state.settings });
  });
  await page.goto(`/tests/functional/daily-brief/index.html?case=${scenario}`);
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(
    'понедельник, 28 декабря'
  );
}

const customize = (page: Page) =>
  page.getByRole('button', { name: 'Настроить', exact: true });

test('lists what is most pressing first, and every row and section opens', async ({
  page,
}) => {
  await openBrief(page, 'filled');
  await expect(page.getByTestId('brief-summary')).toHaveText('Вас ждут 2 дела');

  const actions = page.getByTestId('brief-actions').getByRole('button');
  await expect(actions).toHaveText([
    /Согласовать смету.*Просрочено на 2 дня/,
    /Сдать отчёт.*Срок сегодня/,
  ]);
  await expect(page.getByTestId('brief-mail')).toContainText(
    'Мария Котова · Важное, не прочитано'
  );
  await expect(page.getByTestId('brief-quiet-sources')).toHaveText(
    'Нет нового: Календарь.'
  );

  await actions.first().click();
  await expect(page.getByTestId('opened')).toHaveText('Согласовать смету');
  await page.getByRole('button', { name: 'Документы. Ещё 2' }).click();
  await expect(page.getByTestId('opened')).toHaveText('section documents');
});

test('says that there is nothing only when every source answered', async ({
  page,
}) => {
  await openBrief(page, 'empty');
  await expect(page.getByTestId('brief-empty')).toBeVisible();
  await expect(page.getByTestId('brief-failed')).toHaveCount(0);
});

test('never calls it quiet when a source failed or was not refreshed', async ({
  page,
}) => {
  await openBrief(page, 'partly_failed');
  await expect(page.getByTestId('brief-failed')).toContainText('Почта');
  await expect(page.getByTestId('brief-outdated')).toContainText(
    'Не удалось обновить: Задачи.'
  );
  await expect(page.getByTestId('brief-quiet-sources')).toHaveText(
    'Нет нового: Календарь и Документы.'
  );
  await expect(page.getByTestId('brief-empty')).toHaveCount(0);
  await expect(page.getByTestId('brief-summary')).toHaveCount(0);

  await page
    .getByTestId('brief-failed')
    .getByRole('button', { name: 'Повторить' })
    .click();
  await expect(page.getByTestId('brief-empty')).toBeVisible();
});

test('a brief read once it is due does not open by itself that day', async ({
  page,
}) => {
  const server: Server = { state: chosen() };
  await openBrief(page, 'filled', server);
  await expect.poll(() => server.claimed).toEqual(['2026-12-28']);
});

test('names the sources that failed, keeps the rest and reads them again', async ({
  page,
}) => {
  await openBrief(page, 'failed');
  const failed = page.getByTestId('brief-failed');
  await expect(failed).toContainText('Задачи, Календарь и Почта');
  await expect(page.getByTestId('brief-documents')).toBeVisible();
  await expect(page.getByTestId('brief-actions')).toHaveCount(0);

  await failed.getByRole('button', { name: 'Повторить' }).click();
  await expect(failed).toHaveCount(0);
  await expect(page.getByTestId('brief-actions')).toBeVisible();
});

test('tells a refused source from one that is not connected', async ({
  page,
}) => {
  await openBrief(page, 'gaps');
  await expect(page.getByTestId('brief-no-access')).toHaveText(
    'Нет доступа: Почта.'
  );
  await page
    .getByTestId('brief-connect-meetings')
    .getByRole('button', { name: 'Подключить' })
    .click();
  await expect(page.getByTestId('opened')).toHaveText('connect meetings');
});

test('leaves out a source and saves the time, and undoes a refused save', async ({
  page,
}) => {
  const server: Server = { state: chosen(['a-source-of-a-newer-version']) };
  await openBrief(page, 'filled', server);
  await customize(page).click();

  await page.getByLabel('Не раньше').fill('08:15');
  await page.getByLabel('Не раньше').blur();
  await page.getByText('Почта', { exact: true }).click();
  await expect
    .poll(() => server.state?.settings)
    .toEqual({
      enabled: true,
      showAt: 495,
      hiddenSources: ['a-source-of-a-newer-version', 'mail'],
    });

  server.refuseSaves = true;
  await page.getByText('Задачи', { exact: true }).click();
  await expect(page.getByText(/Настройки брифа не сохранены/)).toBeVisible();
  await expect(page.getByRole('checkbox', { name: 'Задачи' })).toBeChecked();

  await page.getByRole('button', { name: 'Готово' }).click();
  await expect(page.getByTestId('brief-mail')).toHaveCount(0);
  await expect(page.getByTestId('brief-actions')).toBeVisible();
});

test('shows every source when the settings can not be read', async ({
  page,
}) => {
  await openBrief(page, 'filled', {});
  await expect(page.getByTestId('brief-actions')).toBeVisible();
  await customize(page).click();
  await expect(page.getByRole('alert')).toContainText(
    'Не удалось загрузить настройки брифа'
  );
});

test('fits a phone', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await openBrief(page, 'filled');
  await expect(page.getByTestId('brief-documents')).toBeVisible();
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth
    )
  ).toBeLessThanOrEqual(0);
});
