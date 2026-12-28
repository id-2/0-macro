import { expect, type Page, test } from '@playwright/test';

const fixture = '/tests/functional/routine-task-plan/index.html?flow';
const id = '11223344-5566-4777-8000-000000000000';
const first = '11223344-5566-4777-8000-000000000001';
const second = '11223344-5566-4777-8000-000000000002';

function schedule() {
  return {
    id,
    owner: 'macro|owner@example.com',
    kind: 'Agent',
    name: 'Daily review',
    trigger: { type: 'cron', schedule: '0 0 9 * * *', timezone: 'UTC' },
    task: {
      steps: [
        {
          type: 'code',
          id: 'find',
          title: 'Find invoices',
          summary: 'Read invoices',
          source: 'export async function main() { return []; }',
        },
        { type: 'agent', model: 'test-model', instructions: 'Summarize' },
      ],
    },
    enabled: false,
    run_visibility: 'unlisted',
    configuration_revision: 1,
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
    next_run_at: '2099-01-01T09:00:00Z',
  };
}

// Two detail editors with separate query caches share one scheduler. Keep the
// list reader on its old snapshot until its first write, even on window focus.
test('a stale rename cannot roll back an order saved from Canvas', async ({
  page,
  context,
}) => {
  const list = await context.newPage();
  const current = schedule();
  let ids = [first, second];
  const writes: string[] = [];
  const versions: (string | null)[] = [];
  await context.routeWebSocket('**', (socket) => socket.close());
  await context.route('https://**', (route) => route.abort());
  await context.route(
    (url) => url.pathname.includes('/scheduled-actions'),
    async (route) => {
      const request = route.request();
      const url = new URL(request.url());
      const path = url.pathname.replace(/^.*\/scheduled-actions/, '');
      const row =
        request.frame().page() === list && !versions.length
          ? schedule()
          : current;
      const method = request.method();
      if (method === 'GET') {
        if (url.searchParams.has('parent')) return route.fulfill({ json: [] });
        if (!path) return route.fulfill({ json: [row] });
        if (path === `/${id}`) return route.fulfill({ json: row });
        if (path === `/${id}/flow`) {
          return route.fulfill({
            json: {
              scheduleId: id,
              revision: row.configuration_revision,
              nodeIds: ids,
              stepKinds: row.task.steps.map((step) => step.type),
              layoutRevision: 0,
              positions: [],
            },
          });
        }
        return route.fulfill({ json: [] });
      }
      writes.push(`${method} ${path}`);
      if (method === 'PUT' && path === `/${id}/flow/program`) {
        expect(request.postDataJSON()).toEqual({
          expectedRevision: 1,
          expectedLayoutRevision: 0,
          nodeIds: [second, first],
        });
        ids = [second, first];
        current.task.steps.reverse();
        current.configuration_revision++;
        return route.fulfill({ json: current });
      }
      if (method === 'PUT' && path === `/${id}`) {
        const expected = url.searchParams.get('expected_revision');
        versions.push(expected);
        if (expected !== String(current.configuration_revision))
          return route.fulfill({ status: 409, json: {} });
        const body = request.postDataJSON();
        expect(body.task.steps).toEqual(current.task.steps);
        current.name = body.name;
        current.configuration_revision++;
        return route.fulfill({ json: current });
      }
      return route.fulfill({ status: 404, json: {} });
    }
  );
  const title = (p: Page) => p.getByRole('textbox', { name: 'Routine name' });
  await list.goto(fixture);
  await expect(title(list)).toHaveValue(current.name);
  await page.goto(fixture);
  await page.getByRole('tab', { name: 'Canvas' }).click();
  const card = page.locator(`[data-flow-card="${first}"]`);
  await expect(card).toBeVisible();
  await expect(page.getByTestId('flow-inspector')).toContainText(
    'Find invoices'
  );
  await card.press('Alt+ArrowDown');
  await expect(page.getByText('Step order before and after')).toBeVisible();
  await title(list).fill('Old draft');
  await title(list).press('Enter');
  const reload = list.getByRole('button', { name: 'Reload latest' });
  await expect(reload).toBeVisible();
  expect(versions).toEqual(['1']);
  expect(current.name).toBe('Daily review');
  await reload.click();
  await expect(title(list)).toHaveValue(current.name);
  await title(list).fill('Reviewed order');
  await title(list).press('Enter');
  await expect.poll(() => current.name).toBe('Reviewed order');
  expect(versions).toEqual(['1', '2']);
  expect(writes).toEqual([
    `PUT /${id}/flow/program`,
    `PUT /${id}`,
    `PUT /${id}`,
  ]);
  expect(current.task.steps.map((step) => step.type)).toEqual([
    'agent',
    'code',
  ]);
});
