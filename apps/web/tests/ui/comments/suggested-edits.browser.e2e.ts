import { expect, type Page, type Route, test } from '@playwright/test';

type Status = 'pending' | 'applying' | 'accepted' | 'rejected';

const edit = (messageId: string, replacementText: string, status: Status) => ({
  messageId,
  threadId: 'root',
  originalText: 'We ship on Friday.',
  replacementText,
  status,
  createdAt: '2026-01-02T12:00:00Z',
});

/**
 * The storage service's two routes over one passage: an accept writes the text,
 * and any other suggestion for the old text is then refused.
 */
async function serve(page: Page, baseURL: string | undefined, first: Status) {
  const edits = [
    edit('first', 'We ship on Monday.', first),
    edit('second', 'We ship in May.', 'pending'),
  ];
  const decisions: string[] = [];
  let changed = false;
  const answer = (route: Route, status: number, json?: unknown) =>
    route.fulfill({
      status,
      json,
      headers: {
        'access-control-allow-origin': route.request().headers().origin ?? '*',
        'access-control-allow-credentials': 'true',
        'access-control-allow-headers':
          route.request().headers()['access-control-request-headers'] ?? '*',
        'access-control-allow-methods': 'GET, POST',
      },
    });
  await page.route('**/*', async (route) => {
    const url = new URL(route.request().url());
    return url.origin === baseURL ? route.continue() : route.abort();
  });
  await page.route('**/documents/doc/**', async (route) => {
    if (route.request().method() === 'OPTIONS') return answer(route, 204);
    const { pathname } = new URL(route.request().url());
    if (pathname.endsWith('/discussions/root/suggested-edits'))
      return answer(route, 200, { items: edits });
    const id = pathname.split('/').at(-2);
    const { decision } = route.request().postDataJSON();
    decisions.push(`${decision}:${id}`);
    const chosen = edits.find((item) => item.messageId === id);
    if (!chosen) return answer(route, 404);
    if (decision === 'accept' && changed)
      return answer(route, 409, { error: 'text_changed', message: 'changed' });
    if (decision === 'accept') changed = true;
    chosen.status = decision === 'accept' ? 'accepted' : 'rejected';
    return answer(route, 200, chosen);
  });
  await page.routeWebSocket('**/*', (socket) => socket.close());
  await page.addInitScript(() =>
    localStorage.setItem('interface-language-v1', 'en')
  );
  return decisions;
}

async function open(page: Page, query = '', first: Status = 'pending') {
  const decisions = await serve(page, test.info().project.use.baseURL, first);
  await page.goto(`/tests/ui/comments/suggested-edits.html${query}`);
  const card = (id: string) => page.locator(`[data-suggested-edit="${id}"]`);
  await expect(card('first')).toBeVisible();
  return { card, decisions };
}

test('each suggestion waits under its reply, and the accepted one is not overwritten', async ({
  page,
}) => {
  const { card, decisions } = await open(page);
  await expect(
    page.locator('[data-message-id="second"]').locator(card('second'))
  ).toBeVisible();
  await expect(card('first').locator('del')).toHaveText('We ship on Friday.');
  await expect(card('first').locator('ins')).toHaveText('We ship on Monday.');
  await expect(card('second').locator('ins')).toHaveText('We ship in May.');

  await card('second').getByRole('button', { name: 'Accept' }).click();
  await expect(card('second')).toHaveAttribute('data-status', 'accepted');
  await expect(card('second').getByRole('button')).toHaveCount(0);

  await card('first').getByRole('button', { name: 'Accept' }).click();
  await expect(page.getByText('nothing was replaced')).toBeVisible();
  await expect(card('first')).toHaveAttribute('data-status', 'pending');

  await card('first').getByRole('button', { name: 'Reject' }).click();
  await expect(card('first')).toHaveAttribute('data-status', 'rejected');
  expect(decisions).toEqual(['accept:second', 'accept:first', 'reject:first']);
});

test('a viewer without edit access sees the suggestions and decides nothing', async ({
  page,
}) => {
  const { card } = await open(page, '?view-only');
  await expect(card('second')).toBeVisible();
  await expect(card('first').getByRole('button')).toHaveCount(0);
});

test('an interrupted accept can be finished but not rejected', async ({
  page,
}) => {
  const { card } = await open(page, '', 'applying');
  await expect(
    card('first').getByRole('button', { name: 'Reject' })
  ).toHaveCount(0);
  await card('first').getByRole('button', { name: 'Accept' }).click();
  await expect(card('first')).toHaveAttribute('data-status', 'accepted');
});

test('suggestions stay readable once their text is deleted', async ({
  page,
}) => {
  const { card } = await open(page, '?on=deleted-text&view-only');
  await expect(card('second')).toBeVisible();
});

test('a discussion that is not on text asks for no suggestions', async ({
  page,
}) => {
  const asked: string[] = [];
  page.on('request', (request) => {
    if (request.url().endsWith('/suggested-edits')) asked.push(request.url());
  });
  await serve(page, test.info().project.use.baseURL, 'pending');
  await page.goto('/tests/ui/comments/suggested-edits.html?on=document');
  await expect(page.locator('[data-message-id="second"]')).toBeVisible();
  expect(asked).toEqual([]);
});
