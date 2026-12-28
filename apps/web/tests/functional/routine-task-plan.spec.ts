import { readFile } from 'node:fs/promises';
import { expect, type Page, test } from '@playwright/test';

const FIXTURE = '/tests/functional/routine-task-plan/index.html';
const OWNER = 'macro|owner@example.com';
const RUN = { type: 'agent', id: 'run-1' };
const MISSING_CONSENT = {
  error:
    'Paid runs are paused until the responsible user confirms sponsorship consent.',
  reason: 'missing_consent',
};
const PLAN = {
  outcome: 'plan',
  goal: 'A digest of unpaid invoices is in #finance',
  steps: [
    { title: 'Find invoices', description: 'Reads unpaid ones', uses: [] },
    { title: 'Post a digest', description: 'Sums them up', uses: [0] },
  ],
};
const STEPS = [
  {
    type: 'code',
    id: 'find_invoices',
    title: 'Find invoices',
    summary: 'Reads unpaid invoices.',
    source: 'export async function main() { return []; }',
  },
  { type: 'agent', model: 'test-model', instructions: 'Post a digest' },
];

/** The scheduler, as far as a plan needs it. */
async function stubScheduler(
  page: Page,
  options: {
    confirmations?: (number | 'lost')[];
    /** Its payer hasn't agreed to pay for its AI. */
    unpaid?: boolean;
  } = {}
) {
  const calls = {
    previews: [] as string[],
    created: [] as { enabled?: boolean }[],
    confirmed: [] as { version: string; confirmation_id: string }[],
  };
  const confirmations = [...(options.confirmations ?? [])];
  let routine: Record<string, unknown> | undefined;
  let reads = 0;
  let consent: Record<string, unknown> = {
    jobId: 'routine-1',
    jobName: 'Invoice digest',
    configurationRevision: 1,
    requiresPaidSponsorship: true,
    enabled: false,
    status: 'unconfirmed',
    scopeDigest: 'scope',
    termsDigest: 'terms',
    payerUserId: OWNER,
    membershipGeneration: 1,
    actions: [],
    triggerConditions: {
      kind: 'cron',
      description: 'Daily',
      hasConditions: false,
    },
    term: { startsAt: '2026-01-01T00:00:00Z' },
    ceilingMicroUsd: 5_000_000,
  };
  await page.routeWebSocket('**', (socket) => socket.close());
  await page.route('https://**', (route) => route.abort());
  await page.route(
    (url) => url.pathname.includes('/scheduled-actions'),
    async (route) => {
      const path = new URL(route.request().url()).pathname.replace(
        /^.*\/scheduled-actions/,
        ''
      );
      const call = `${route.request().method()} ${path}`;
      const body = () => route.request().postDataJSON();
      if (call === 'POST /task-plans/preview') {
        calls.previews.push(body().task);
        return route.fulfill({
          json: body().task.includes('#finance')
            ? PLAN
            : { outcome: 'clarification', question: 'Which channel?' },
        });
      }
      if (call === 'POST /drafts')
        return route.fulfill({
          json: {
            outcome: 'routine',
            name: 'Invoice digest',
            trigger: {
              type: 'cron',
              schedule: '0 0 9 * * *',
              timezone: 'UTC',
            },
            steps: STEPS,
            problems: [],
            created: [],
          },
        });
      if (call === 'POST ') {
        calls.created.push(body());
        routine = {
          ...body(),
          id: 'routine-1',
          owner: OWNER,
          created_at: '2026-01-01T00:00:00Z',
          updated_at: '2026-01-01T00:00:00Z',
          configuration_revision: 1,
          next_run_at: '2099-01-01T09:00:00Z',
        };
        return route.fulfill({ json: routine });
      }
      if (new URL(route.request().url()).searchParams.has('parent'))
        return route.fulfill({ json: [] });
      if (call === 'GET ')
        return route.fulfill({ json: routine ? [routine] : [] });
      if (call === 'GET /routine-1') return route.fulfill({ json: routine });
      if (call === 'GET /routine-1/plan') {
        reads += 1;
        return route.fulfill({
          json: {
            version: 'version-1',
            confirmation_id: `confirmation-${reads}`,
            first: STEPS[0],
            second: { instructions: 'Post a digest' },
          },
        });
      }
      if (call === 'POST /routine-1/plan/execute') {
        calls.confirmed.push(body());
        const answer = confirmations.shift() ?? 200;
        if (answer === 'lost') return route.abort('connectionreset');
        if (answer === 402)
          return route.fulfill({ status: 402, json: MISSING_CONSENT });
        // Code runs first, so the answer comes before the agent's session.
        return route.fulfill({
          status: answer,
          json: {
            action_id: 'routine-1',
            chat_id: null,
            resource: null,
            run_id: 'record-1',
          },
        });
      }
      if (call === 'GET /routine-1/sponsorship' && options.unpaid)
        return route.fulfill({ json: consent });
      if (call === 'POST /routine-1/sponsorship/confirm') {
        consent = { ...consent, status: 'confirmed', termsVersion: 1 };
        return route.fulfill({ json: consent });
      }
      if (call === 'GET /routine-1/history')
        return route.fulfill({
          json: calls.confirmed.length
            ? [
                {
                  id: 'record-1',
                  start_time: '2026-01-01T00:00:00Z',
                  end_time: '2026-01-01T00:01:00Z',
                  is_success: true,
                  result: { version: 1, resource: RUN },
                },
              ]
            : [],
        });
      if (call.startsWith('GET ')) return route.fulfill({ json: [] });
      return route.fulfill({ status: 404, json: {} });
    }
  );
  return calls;
}

async function createFromPlan(page: Page) {
  await page.goto(FIXTURE);
  await page
    .getByRole('textbox', { name: 'Describe your routine' })
    .fill('Send a digest of unpaid invoices');
  await page.getByRole('button', { name: 'Preview plan' }).click();
  await page.getByRole('textbox', { name: 'Your answer' }).fill('#finance');
  await page.getByRole('button', { name: 'Continue' }).click();
  await page.getByRole('button', { name: 'Create routine from plan' }).click();
  await page.getByRole('button', { name: 'Save Invoice digest' }).click();
}

test('a task becomes a plan, a switched-off routine and one confirmed run', async ({
  page,
}) => {
  const calls = await stubScheduler(page);
  await createFromPlan(page);
  const panel = page.getByRole('region', { name: 'Plan', exact: true });
  await panel.getByRole('button', { name: 'Review plan' }).click();
  await expect(panel.getByText('Post a digest')).toBeVisible();
  expect(calls.previews).toEqual([
    'Send a digest of unpaid invoices',
    'Send a digest of unpaid invoices\n\nWhich channel?\n#finance',
  ]);
  expect(calls.created).toHaveLength(1);
  expect(calls.created[0].enabled).toBe(false);
  expect(calls.confirmed).toHaveLength(0);

  await panel.getByRole('button', { name: 'Confirm and run once' }).click();
  await expect(panel.getByRole('status')).toContainText('Running');
  expect(calls.confirmed).toEqual([
    { version: 'version-1', confirmation_id: 'confirmation-1' },
  ]);

  await page.getByRole('button', { name: 'Run ended' }).click();
  await expect(panel.getByRole('status')).toContainText('The run finished');
  await panel.getByRole('button', { name: 'Open the run' }).click();
  await expect(page.getByTestId('opened-run')).toHaveText(RUN.id);
});

test('a lost answer is retried under the same confirmation', async ({
  page,
}) => {
  const calls = await stubScheduler(page, { confirmations: ['lost', 409] });
  await createFromPlan(page);
  const panel = page.getByRole('region', { name: 'Plan', exact: true });
  const confirm = panel.getByRole('button', { name: 'Confirm and run once' });
  await panel.getByRole('button', { name: 'Review plan' }).click();
  await confirm.click();
  await expect(panel.getByRole('status')).toContainText('may have started');
  await confirm.click();
  await expect(panel.getByRole('status')).toContainText('No new run');
  await expect(confirm).toHaveCount(0);
  expect(calls.confirmed.map((sent) => sent.confirmation_id)).toEqual([
    'confirmation-1',
    'confirmation-1',
  ]);
});

test('a refused confirmation starts over with a new one', async ({ page }) => {
  const calls = await stubScheduler(page, { confirmations: [422, 400, 200] });
  await createFromPlan(page);
  const panel = page.getByRole('region', { name: 'Plan', exact: true });
  const confirm = panel.getByRole('button', { name: 'Confirm and run once' });
  const reviewAgain = panel.getByRole('button', { name: 'Review again' });
  await panel.getByRole('button', { name: 'Review plan' }).click();
  await confirm.click();
  await expect(panel.getByRole('status')).toContainText('wasn’t started');
  await reviewAgain.click();
  await confirm.click();
  await expect(panel.getByRole('status')).toContainText('the routine changed');
  await reviewAgain.click();
  await confirm.click();
  await expect(panel.getByRole('status')).toContainText('Running');
  expect(
    new Set(calls.confirmed.map((sent) => sent.confirmation_id)).size
  ).toBe(3);
});

test('a run nobody agreed to pay for says so, and where to agree', async ({
  page,
}) => {
  await stubScheduler(page, { confirmations: [402, 200], unpaid: true });
  await createFromPlan(page);
  const panel = page.getByRole('region', { name: 'Plan', exact: true });
  const toConsent = panel.getByRole('button', {
    name: 'Go to payment consent',
  });
  const consent = page.getByRole('region', {
    name: 'Payment sponsorship consent',
  });
  // Said before the first confirmation, not only once it is refused.
  await expect(toConsent).toBeVisible();
  await panel.getByRole('button', { name: 'Review plan' }).click();
  await panel.getByRole('button', { name: 'Confirm and run once' }).click();
  await expect(panel.getByRole('status')).toContainText(
    'You haven’t agreed to pay for its AI yet'
  );
  await toConsent.click();
  await expect(consent).toBeFocused();
  await consent.getByRole('button', { name: 'Confirm sponsorship' }).click();
  await expect(toConsent).toHaveCount(0);
  await panel.getByRole('button', { name: 'Review again' }).click();
  await panel.getByRole('button', { name: 'Confirm and run once' }).click();
  await expect(panel.getByRole('status')).toContainText('Running');
});

test('leaving a plan gives the task back and creates nothing', async ({
  page,
}) => {
  const calls = await stubScheduler(page);
  await page.goto(FIXTURE);
  const box = page.getByRole('textbox', { name: 'Describe your routine' });
  await box.fill('Post unpaid invoices in #finance');
  await page.getByRole('button', { name: 'Preview plan' }).click();
  await expect(page.getByText('Find invoices')).toBeVisible();
  await page.getByRole('button', { name: 'Edit task' }).click();
  await expect(box).toHaveValue('Post unpaid invoices in #finance');
  expect(calls.created).toHaveLength(0);
});

test('a private commitment requires a matching quote and never schedules a send', async ({
  page,
}) => {
  const calls = await stubScheduler(page);
  await page.goto(FIXTURE + '?lang=en');
  await page.getByRole('button', { name: 'Review a message' }).click();
  const message = page.getByLabel('Original message', { exact: true });
  await message.fill('Private note. Send the quote on Friday.');
  await message.evaluate((element) => {
    if (element instanceof HTMLTextAreaElement)
      element.setSelectionRange(14, 39);
  });
  await page.getByRole('button', { name: 'Use as source quote' }).click();
  await expect(page.getByLabel('Source quote', { exact: true })).toHaveValue(
    'Send the quote on Friday.'
  );
  await page.getByLabel('Commitment', { exact: true }).fill('Send estimate');
  await page
    .getByLabel('Due date and time', { exact: true })
    .fill('2099-02-20T17:00');
  await page.getByLabel('UTC offset', { exact: true }).fill('+03:00');
  const accept = page.getByRole('button', { name: 'Confirm locally' });
  await accept.click();
  const calendar = page.getByRole('link', { name: 'Download reminder (.ics)' });
  await expect(calendar).toBeVisible();
  const download = page.waitForEvent('download');
  await calendar.click();
  const contents = await readFile(await (await download).path(), 'utf8');
  expect(contents).toContain('SUMMARY:Send estimate');
  expect(contents).toContain('DTSTART:20990220T140000Z');
  expect(contents).not.toContain('Private note');
  expect(contents).not.toContain('Send the quote');
  await message.fill('Changed source.');
  await expect(calendar).toHaveCount(0);
  await expect(accept).toBeDisabled();
  await page.getByRole('button', { name: 'Move Source quote earlier' }).click();
  await page.getByText('Reuse this layout', { exact: true }).click();
  const exported = await page
    .getByLabel('Layout JSON', { exact: true })
    .inputValue();
  expect(JSON.parse(exported)).toEqual({
    kind: 'rox.commitment',
    version: 1,
    fields: ['quote', 'promise', 'deadline', 'draft'],
    leadMinutes: 60,
  });
  await page.getByRole('button', { name: 'Close and clear' }).click();
  await page.getByRole('button', { name: 'Review a message' }).click();
  await expect(message).toHaveValue('');
  await page.getByText('Reuse this layout', { exact: true }).click();
  await page.getByLabel('Paste a layout', { exact: true }).fill(exported);
  await page.getByRole('button', { name: 'Apply layout' }).click();
  await expect(page.getByLabel('Layout JSON', { exact: true })).toHaveValue(
    exported
  );
  await expect(accept).toBeDisabled();
  expect(calls.previews).toEqual([]);
  expect(calls.created).toEqual([]);
  expect(calls.confirmed).toEqual([]);
});
