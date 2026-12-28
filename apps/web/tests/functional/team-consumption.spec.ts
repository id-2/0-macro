import { expect, type Page, test } from '@playwright/test';

const fixture = '/tests/functional/team-consumption/index.html';

const NONE = {
  calls: 0,
  inputTokens: 0,
  outputTokens: 0,
  cachedTokens: 0,
  audioMs: 0,
  costNanoUsd: 0,
  browserCostNanoUsd: 0,
  unpricedCalls: 0,
  ownKeyCalls: 0,
};
const FIRST = {
  ...NONE,
  calls: 2,
  inputTokens: 1000,
  costNanoUsd: 1_000_000_000,
};
const SECOND = {
  ...NONE,
  calls: 1,
  costNanoUsd: 250_000_000,
  browserCostNanoUsd: 250_000_000,
  unpricedCalls: 1,
};
const USED = {
  total: {
    ...FIRST,
    calls: 3,
    costNanoUsd: 1_250_000_000,
    browserCostNanoUsd: 250_000_000,
    unpricedCalls: 1,
  },
  days: [
    { day: '2026-12-02', used: FIRST },
    { day: '2026-12-03', used: SECOND },
  ],
  resources: [
    { resource: { feature: 'chat', model: 'model-a' }, used: FIRST },
    {
      resource: { feature: 'bot_background', model: 'cloudflare-browser-run' },
      used: SECOND,
    },
  ],
};
const NOTHING = { total: NONE, days: [], resources: [] };

const report = (from: string, to: string) => ({
  from,
  to,
  readAt: '2026-12-28T02:00:00Z',
  recordedSince: '2026-11-01T00:00:00Z',
  team: USED,
  members: [
    {
      userId: 'macro|anna@example.test',
      seat: 'current',
      agent: false,
      countedSince: '2026-11-01T00:00:00Z',
      disk: { usedBytes: 0, quotaBytes: 1000, complete: true },
      used: USED,
    },
    {
      userId: 'macro|gone@example.test',
      seat: 'former',
      agent: false,
      countedSince: '2026-12-02T00:00:00Z',
      disk: null,
      used: NOTHING,
    },
    {
      userId: 'macro|unknown@example.test',
      seat: 'current',
      agent: false,
      countedSince: null,
      disk: null,
      used: NOTHING,
    },
  ],
});
type Report = ReturnType<typeof report>;

/**
 * Opens the section at 02:00 UTC on 28 December 2026. `answer` changes what
 * the server says, or gives the status it fails with.
 */
async function open(
  page: Page,
  {
    answer = (ready) => ready,
    query = '',
  }: { answer?: (ready: Report) => object | number; query?: string } = {}
) {
  const asked: string[] = [];
  await page.clock.setFixedTime('2026-12-28T02:00:00Z');
  await page.routeWebSocket('**', (socket) => socket.close());
  await page.route('https://**', (route) => route.abort());
  await page.route('**/__macro_dev/**', (route) => route.abort());
  await page.route('**/team/consumption?*', (route) => {
    const { searchParams } = new URL(route.request().url());
    const from = searchParams.get('from') ?? '';
    const to = searchParams.get('to') ?? '';
    asked.push(`${from} ${to}`);
    const said = answer(report(from, to));
    return typeof said === 'number'
      ? route.fulfill({ status: said, json: { message: 'no' } })
      : route.fulfill({ json: said });
  });
  await page.goto(`${fixture}?${query}`, { waitUntil: 'commit' });
  await expect(
    page.getByRole('heading', { name: /Usage by person|Расход по людям/ })
  ).toBeVisible({ timeout: 30_000 });
  return asked;
}

const member = (page: Page, name: string) =>
  page.locator(`[data-consumption-member="macro|${name}@example.test"]`);

test('starts with this month and says who was counted from when', async ({
  page,
}) => {
  const asked = await open(page);
  await expect(member(page, 'anna')).toContainText('$1.25');
  expect(asked).toEqual(['2026-12-01 2026-12-28']);
  await expect(member(page, 'gone')).toContainText('No longer on the team');
  await expect(member(page, 'gone')).toContainText('Counted since');
  // Nothing is known of them, which is not the same as a cost of $0.
  await expect(member(page, 'unknown')).toContainText('Not counted');
  await expect(member(page, 'unknown')).not.toContainText('$');
});

test('breaks a person down by day and by resource with one total', async ({
  page,
}) => {
  await open(page);
  const anna = member(page, 'anna');
  await anna.getByRole('button', { name: /^Details/ }).click();
  const rows = anna.getByRole('table').getByRole('row');
  await expect(rows.nth(1)).toContainText('Dec 2, 2026');
  await expect(rows.last()).toContainText('$1.25');
  await expect(rows.last()).toContainText('not in the sum: 1');

  await anna.getByText('By resource', { exact: true }).click();
  await expect(rows.nth(1)).toContainText('Chat');
  await expect(rows.nth(1)).toContainText('model-a');
  await expect(rows.nth(2)).toContainText('Browser for a bot');
  await expect(rows.last()).toContainText('$1.25');
});

test('reads last month, and a custom period starts from the one shown', async ({
  page,
}) => {
  const asked = await open(page);
  await expect(member(page, 'anna')).toBeVisible();
  await page.getByText('Last month', { exact: true }).click();
  await expect.poll(() => asked.at(-1)).toBe('2026-11-01 2026-11-30');
  await page.getByText('Custom', { exact: true }).click();
  await expect(page.getByRole('button', { name: /First day/ })).toContainText(
    'Nov 1, 2026'
  );
  await expect(page.getByRole('button', { name: /Last day/ })).toContainText(
    'Nov 30, 2026'
  );
  // The same days are not added up twice.
  expect(asked).toHaveLength(2);
});

test('says that a period is empty, not that it failed', async ({ page }) => {
  await open(page, {
    answer: (ready) => ({ ...ready, team: NOTHING, members: [] }),
  });
  await expect(
    page.getByText('No usage recorded for this period.')
  ).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('says since when the team’s records exist', async ({ page }) => {
  await open(page, {
    answer: (ready) => ({ ...ready, recordedSince: '2026-12-15T04:11:00Z' }),
  });
  await expect(page.getByText(/has been recorded since/)).toBeVisible();
});

test('tells a period too long to add up from a failure', async ({ page }) => {
  let status = 503;
  await open(page, { answer: () => status });
  await expect(page.getByRole('alert')).toContainText('Choose a shorter one');
  status = 500;
  await page.getByRole('button', { name: 'Try again' }).click();
  await expect(page.getByRole('alert')).toContainText('Could not load');
});

test('keeps the report on screen when a refresh fails', async ({ page }) => {
  let failing = false;
  await open(page, { answer: (ready) => (failing ? 500 : ready) });
  await expect(member(page, 'anna')).toContainText('$1.25');
  failing = true;
  await page.getByRole('button', { name: 'Refresh' }).click();
  await expect(page.getByRole('alert')).toContainText('Could not refresh');
  await expect(member(page, 'anna')).toContainText('$1.25');
});

test('fits a phone with the details open', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, { query: 'phone&lang=ru' });
  const anna = member(page, 'anna');
  await anna.getByRole('button').click();
  await expect(anna.getByRole('table')).toBeVisible();
  const overflow = await page
    .locator('[data-settings-page]')
    .evaluate((root) => root.scrollWidth - root.clientWidth);
  expect(overflow).toBe(0);
});
