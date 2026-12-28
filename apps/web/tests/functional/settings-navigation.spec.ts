import { createHash } from 'node:crypto';
import { expect, type Page, test } from '@playwright/test';
import type {
  CreateImport,
  ImportItemReceipt,
  ImportJob,
  ImportRollbackReport,
} from '../../src/lib/service-clients/service-email/generated/schemas';
import { routeFlagPig } from '../flagpig-fake';

const fixture = '/tests/functional/settings-navigation/index.html';

const hubTabsFixture = '/tests/functional/settings-navigation/hub-tabs.html';

async function openFixture(
  page: Page,
  width: number,
  height: number,
  path = fixture
) {
  await page.setViewportSize({ width, height });
  // The app defaults to Russian independently of the browser locale.
  await page.addInitScript(() => {
    localStorage.setItem('interface-language-v1', 'en');
  });
  await page.routeWebSocket('**', (socket) => socket.close());
  await page.route('https://**', (route) => route.abort());
  await page.route('**/__macro_dev/**', (route) => route.abort());
  await page.goto(path, { waitUntil: 'commit' });
}

test('closes the narrow navigation overlay and reveals the target when picking a search result', async ({
  page,
}) => {
  await openFixture(page, 390, 844);

  await page.getByRole('button', { name: 'Show navigation' }).click();
  await expect(
    page.getByRole('button', { name: 'Close navigation backdrop' })
  ).toBeVisible();

  await page.getByRole('searchbox').fill('blocked');
  await page.getByRole('button', { name: /^Blocked domains/ }).click();

  await expect(
    page.getByRole('button', { name: 'Close navigation backdrop' })
  ).toHaveCount(0);
  const target = page.locator('[data-settings-target="blocked-domains"]');
  await expect(target).toBeFocused();
  await expect(target).toBeInViewport();
});

for (const reducedMotion of ['no-preference', 'reduce'] as const) {
  test(`closes the narrow overlay on pointer section selection without click-through (${reducedMotion})`, async ({
    page,
  }) => {
    await page.emulateMedia({ reducedMotion });
    await openFixture(page, 390, 844);

    await page.getByRole('button', { name: 'Show navigation' }).click();
    await expect(
      page.getByRole('button', { name: 'Close navigation backdrop' })
    ).toBeVisible();

    await page.getByRole('button', { name: 'CRM', exact: true }).click();

    await expect(
      page.getByRole('button', { name: 'Close navigation backdrop' })
    ).toHaveCount(0);
    await expect(
      page.getByRole('heading', { name: 'CRM', level: 1 })
    ).toBeVisible();
    await expect(page.getByText('Underneath clicks: 0')).toBeVisible();
    await expect(page.locator('[data-settings-panel]')).toBeFocused();
  });
}

test('closes the narrow overlay on keyboard section selection and keeps panel focus', async ({
  page,
}) => {
  await openFixture(page, 390, 844);

  await page.getByRole('button', { name: 'Show navigation' }).click();
  const crmButton = page.getByRole('button', { name: 'CRM', exact: true });
  await crmButton.focus();
  await page.keyboard.press('Enter');

  await expect(
    page.getByRole('button', { name: 'Close navigation backdrop' })
  ).toHaveCount(0);
  await expect(
    page.getByRole('heading', { name: 'CRM', level: 1 })
  ).toBeVisible();
  await expect(page.locator('[data-settings-panel]')).toBeFocused();
});

test('keeps docked navigation open on wide viewports when picking a search result or section', async ({
  page,
}) => {
  await openFixture(page, 1280, 800);

  await expect(
    page.getByRole('button', { name: 'Hide navigation' })
  ).toBeVisible();

  await page.getByRole('searchbox').fill('blocked');
  await page.getByRole('button', { name: /^Blocked domains/ }).click();

  await expect(
    page.getByRole('button', { name: 'Hide navigation' })
  ).toBeVisible();
  await expect(
    page.getByRole('button', { name: 'Show navigation' })
  ).toHaveCount(0);
  await expect(
    page.locator('[data-settings-target="blocked-domains"]')
  ).toBeFocused();

  await page.getByRole('searchbox').fill('');
  await page.getByRole('button', { name: 'Account', exact: true }).click();

  await expect(
    page.getByRole('heading', { name: 'Account', level: 1 })
  ).toBeVisible();
  await expect(
    page.getByRole('button', { name: 'Hide navigation' })
  ).toBeVisible();
});

test('selects hub tabs by click and keyboard, with focus on the shown tab', async ({
  page,
}) => {
  await openFixture(page, 390, 844, hubTabsFixture);
  const section = page.locator('output');
  const tab = (name: string) => page.getByRole('tab', { name });

  await tab('Extensions').click();
  await expect(section).toHaveText('extensions');
  await page.keyboard.press('End');
  await expect(section).toHaveText('bots');
  await expect(tab('Webhook bots')).toBeFocused();
  await expect(tab('Webhook bots')).toBeInViewport({ ratio: 1 });
  await page.keyboard.press('ArrowRight');
  await expect(section).toHaveText('catalog');
  await expect(tab('Catalog')).toBeFocused();
  await expect(tab('Catalog')).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole('tab', { selected: true })).toHaveCount(1);
});

for (const width of [390, 1280]) {
  test.describe(`mail import at ${width}px`, () => {
    test.use({
      viewport: { width, height: 844 },
      isMobile: width < 600,
      hasTouch: width < 600,
    });
    test(`imports EML only after approval and resumes matching pending content (${width}px)`, async ({
      page,
    }, testInfo) => {
      const pageErrors: string[] = [];
      const consoleErrors: string[] = [];
      page.on('pageerror', (error) => pageErrors.push(error.message));
      page.on('console', (message) => {
        if (message.type() === 'error') consoleErrors.push(message.text());
      });
      let job: ImportJob | undefined;
      let manifest: CreateImport | undefined;
      const plans: CreateImport[] = [];
      let failFirstPlan = true;
      const uploads: { key: string; bytes: Buffer }[] = [];
      let failFirstUpload = true;
      const itemReads: string[] = [];
      let jobReads = 0;
      const receiptFor = (
        current: ImportJob,
        key: string
      ): ImportItemReceipt => ({
        job_id: current.id,
        target_link_id: current.target_link_id,
        job_state: current.state,
        item: current.entries.find((item) => item.entry.key === key)!,
        updated_at: current.updated_at,
      });
      const summarize = (value: ImportJob): ImportJob => ({
        ...value,
        counts: {
          total: value.entries.length,
          pending: value.entries.filter((item) => item.state === 'pending')
            .length,
          imported: value.entries.filter((item) => item.state === 'imported')
            .length,
          already_present: 0,
          failed: value.entries.filter((item) => item.state === 'failed')
            .length,
          total_bytes: value.entries.reduce(
            (sum, item) => sum + item.entry.size,
            0
          ),
          imported_bytes: value.entries
            .filter((item) => item.state === 'imported')
            .reduce((sum, item) => sum + item.entry.size, 0),
        },
      });
      await page.route('**/email/imports**', async (route) => {
        const request = route.request();
        const path = new URL(request.url()).pathname;
        if (request.method() === 'POST' && path === '/email/imports') {
          manifest = request.postDataJSON() as CreateImport;
          plans.push(manifest);
          job = summarize({
            id: manifest.id,
            target_link_id: manifest.target_link_id,
            fallback_received_at: manifest.fallback_received_at,
            created_at: manifest.fallback_received_at,
            updated_at: manifest.fallback_received_at,
            state: 'planned',
            entries: manifest.entries.map((entry) => ({
              entry,
              state: 'pending',
              deleted: false,
              already_present: false,
              error: null,
              message_id: null,
              thread_id: null,
            })),
            counts: {
              total: 0,
              pending: 0,
              imported: 0,
              already_present: 0,
              failed: 0,
              total_bytes: 0,
              imported_bytes: 0,
            },
          });
          if (failFirstPlan) {
            failFirstPlan = false;
            await route.fulfill({
              status: 503,
              json: { error: 'receipt_lost' },
            });
            return;
          }
        } else if (
          request.method() === 'POST' &&
          path.endsWith('/control') &&
          job
        ) {
          const { action } = request.postDataJSON();
          let state: ImportJob['state'] = 'running';
          if (action === 'pause') state = 'paused';
          if (action === 'cancel') state = 'cancelled';
          job = { ...job, state };
        } else if (
          request.method() === 'GET' &&
          path.includes('/items/') &&
          job
        ) {
          const key = path.split('/').at(-1)!;
          itemReads.push(key);
          await route.fulfill({ json: receiptFor(job, key) });
          return;
        } else if (request.method() === 'PUT' && job) {
          const key = path.split('/').at(-1)!;
          const bytes = request.postDataBuffer()!;
          // Like the app's email client, the fixture opts in to compact receipts.
          expect(new URL(request.url()).searchParams.get('receipt')).toBe(
            'item'
          );
          uploads.push({ key, bytes });
          if (failFirstUpload) {
            failFirstUpload = false;
            await route.fulfill({
              status: 503,
              json: { error: 'storage_unavailable' },
            });
            return;
          }
          const entry = job.entries.find((item) => item.entry.key === key)!;
          expect(createHash('sha256').update(bytes).digest('hex')).toBe(
            entry.entry.sha256
          );
          expect(bytes.length).toBe(entry.entry.size);
          job = summarize({
            ...job,
            entries: job.entries.map((item) =>
              item === entry
                ? {
                    ...item,
                    state: 'imported',
                    message_id: key,
                    thread_id: key,
                  }
                : item
            ),
          });
          if (job.counts.pending === 0) job = { ...job, state: 'completed' };
          await route.fulfill({ json: receiptFor(job, key) });
          return;
        } else if (request.method() === 'GET' && path !== '/email/imports') {
          jobReads++;
        }
        await route.fulfill({
          json:
            path === '/email/imports' && request.method() === 'GET'
              ? { jobs: job ? [job] : [], next_cursor: null }
              : job,
        });
      });
      await openFixture(page, width, 844);
      if (width < 600)
        await page.getByRole('button', { name: 'Show navigation' }).click();
      await page.getByRole('button', { name: 'Email', exact: true }).click();
      const first = Buffer.from(
        'From: sender@example.test\r\nTo: archive@example.test\r\nSubject: First\r\n\r\nStored message one.'
      );
      const second = Buffer.from(
        'From: sender@example.test\r\nTo: archive@example.test\r\nSubject: Second\r\n\r\nStored message two.'
      );
      const input = page.locator('input[type="file"]');
      await input.setInputFiles([
        { name: 'first.eml', mimeType: 'message/rfc822', buffer: first },
        { name: 'second.eml', mimeType: 'message/rfc822', buffer: second },
      ]);
      await expect(
        page.getByRole('button', { name: 'Retry this plan', exact: true })
      ).toBeVisible();
      await expect(
        page.getByRole('combobox', { name: 'Destination inbox' })
      ).toHaveCount(0);
      // The native file input also has a button role; the visible chooser is gone.
      await expect(
        page
          .getByRole('button', { name: 'Choose EML files', exact: true })
          .and(page.locator('button'))
      ).toHaveCount(0);
      await input.setInputFiles({
        name: 'replacement.eml',
        mimeType: 'message/rfc822',
        buffer: Buffer.from(first.toString().replace('First', 'Other')),
      });
      expect(plans).toHaveLength(1);
      expect(uploads).toHaveLength(0);
      await page
        .getByRole('button', { name: 'Retry this plan', exact: true })
        .click();
      const confirm = page.getByRole('button', {
        name: 'Import 2 messages',
        exact: true,
      });
      await expect(confirm).toBeEnabled();
      expect(plans).toHaveLength(2);
      expect(plans[1]).toEqual(plans[0]);
      expect(uploads).toHaveLength(0);
      expect(await page.evaluate(() => window.innerWidth)).toBe(width);
      expect(manifest?.id).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-7/);
      expect(
        manifest?.entries.map((entry) => ({
          sha256: entry.sha256,
          read: entry.is_read,
          starred: entry.is_starred,
        }))
      ).toEqual([
        {
          sha256: createHash('sha256').update(first).digest('hex'),
          read: true,
          starred: false,
        },
        {
          sha256: createHash('sha256').update(second).digest('hex'),
          read: true,
          starred: false,
        },
      ]);
      await confirm.scrollIntoViewIfNeeded();
      await expect(confirm).toBeInViewport();
      await page.screenshot({
        path: testInfo.outputPath(`mail-import-plan-${width}.png`),
      });
      await confirm.click();
      await expect(
        page.getByText('1 imported · 0 failed · 1 remaining')
      ).toBeVisible();
      expect(uploads).toHaveLength(2);
      // The failed reply is reconciled by reading that one item, without
      // resending bytes; the full job is read once when the run ends.
      expect(itemReads).toEqual([uploads[0].key]);
      await expect.poll(() => jobReads).toBe(1);
      await page
        .getByRole('button', { name: 'Refresh', exact: true })
        .first()
        .click();
      await expect(
        page.getByRole('button', {
          name: 'Continue with 0 messages',
          exact: true,
        })
      ).toBeDisabled();
      await input.setInputFiles({
        name: 'first.eml',
        mimeType: 'message/rfc822',
        buffer: Buffer.from(first.toString().replace('First', 'Other')),
      });
      await expect(
        page.getByRole('button', {
          name: 'Continue with 0 messages',
          exact: true,
        })
      ).toBeDisabled();
      await input.setInputFiles({
        name: 'renamed.eml',
        mimeType: 'message/rfc822',
        buffer: first,
      });
      await page
        .getByRole('button', { name: 'Continue with 1 message', exact: true })
        .click();
      await expect(
        page.getByText('2 imported · 0 failed · 0 remaining')
      ).toBeVisible();
      expect(uploads).toHaveLength(3);
      expect(job?.entries.map((item) => item.state)).toEqual([
        'imported',
        'imported',
      ]);
      await page
        .getByRole('button', { name: 'Open message', exact: true })
        .first()
        .click();
      await expect(page.getByTestId('opened-import-thread')).toHaveText(
        `/app/mail/${manifest!.entries[0].key}`
      );
      expect(
        await page.evaluate(
          () => document.documentElement.scrollWidth <= window.innerWidth
        )
      ).toBe(true);
      await page.screenshot({
        path: testInfo.outputPath(`mail-import-completed-${width}.png`),
      });
      await testInfo.attach('browser-console-errors', {
        body: JSON.stringify(consoleErrors, null, 2),
        contentType: 'application/json',
      });
      expect(pageErrors).toEqual([]);
    });

    test(`rolls back only after a counted confirmation and offers catch-up (${width}px)`, async ({
      page,
    }, testInfo) => {
      const names = ['first.eml', 'second.eml', 'moved.eml', 'earlier.eml'];
      let job: ImportJob = {
        id: 'finished-import',
        target_link_id: 'archive-inbox',
        state: 'completed',
        created_at: '2026-12-24T10:00:00Z',
        updated_at: '2026-12-24T10:00:00Z',
        fallback_received_at: '2026-12-24T10:00:00Z',
        source: { key: 'a'.repeat(64), kind: 'gmail', cursors: [] },
        counts: {
          total: 4,
          pending: 0,
          imported: 4,
          already_present: 1,
          failed: 0,
          total_bytes: 40,
          imported_bytes: 40,
        },
        entries: names.map((filename) => ({
          state: 'imported',
          deleted: false,
          already_present: filename === 'earlier.eml',
          message_id: filename,
          thread_id: filename,
          entry: {
            key: filename,
            filename,
            sha256: 'b'.repeat(64),
            size: 10,
            is_read: true,
            is_starred: false,
          },
        })),
      };
      const kept = [
        {
          key: 'moved.eml',
          filename: 'moved.eml',
          message_id: 'moved.eml',
          thread_id: 'moved.eml',
        },
      ];
      const report = (done: boolean): ImportRollbackReport => ({
        job_id: job.id,
        target_link_id: job.target_link_id,
        rolled_back_at: done ? '2026-12-24T11:00:00Z' : null,
        removable: done ? 0 : 2,
        removed: done ? 2 : 0,
        already_deleted: 0,
        already_present: 1,
        kept,
      });
      const rollbacks: string[] = [];
      await page.route('**/email/imports**', async (route) => {
        const request = route.request();
        const path = new URL(request.url()).pathname;
        if (path.endsWith('/rollback')) {
          rollbacks.push(request.method());
          const done = request.method() === 'POST';
          if (done)
            job = {
              ...job,
              rolled_back_at: '2026-12-24T11:00:00Z',
              entries: job.entries.map((item) => {
                if (item.already_present) return item;
                return item.entry.key === 'moved.eml'
                  ? { ...item, rollback: 'kept' }
                  : { ...item, rollback: 'removed', deleted: true };
              }),
            };
          await route.fulfill({ json: report(done) });
          return;
        }
        await route.fulfill({
          json:
            path === '/email/imports'
              ? { jobs: [job], next_cursor: null }
              : job,
        });
      });
      await openFixture(page, width, 844);
      if (width < 600)
        await page.getByRole('button', { name: 'Show navigation' }).click();
      await page.getByRole('button', { name: 'Email', exact: true }).click();
      await page.getByRole('button', { name: 'View import' }).click();
      await expect(
        page.getByText('1 message was already here from an earlier import')
      ).toBeVisible();

      await page.getByRole('button', { name: 'Catch up', exact: true }).click();
      await page.getByLabel('Mailbox address').fill('owner@example.test');
      await expect(page.getByText('rox_import.py since')).toBeVisible();
      await expect(page.getByText('--since ~/rox-mail-import/')).toBeVisible();
      await page.getByRole('button', { name: 'Catch up', exact: true }).click();
      await expect(page.getByText('rox_import.py since')).toHaveCount(0);

      const rollBack = page.getByRole('button', {
        name: 'Roll back',
        exact: true,
      });
      await rollBack.click();
      const dialog = page.getByRole('dialog');
      await expect(
        dialog.getByText('2 messages copied by this import will be deleted')
      ).toBeVisible();
      await expect(dialog.getByText('moved.eml')).toBeVisible();
      await page.screenshot({
        path: testInfo.outputPath(`mail-import-rollback-${width}.png`),
      });
      await page.keyboard.press('Escape');
      await expect(dialog).toHaveCount(0);
      expect(rollbacks).toEqual(['GET']);

      await rollBack.click();
      await dialog
        .getByRole('button', { name: 'Delete 2 messages', exact: true })
        .click();
      await expect(
        page.getByText('Rolled back: 2 removed · 1 kept')
      ).toBeVisible();
      await expect(dialog).toHaveCount(0);
      expect(rollbacks).toEqual(['GET', 'GET', 'POST']);
      await expect(rollBack).toHaveCount(0);
      const files = page.getByRole('region', {
        name: 'Import files and results',
      });
      await expect(files.getByText('Removed by the rollback')).toHaveCount(2);
      await expect(
        files.getByText(
          'Changed or used after the import, so the rollback kept it'
        )
      ).toHaveCount(1);
      await page.screenshot({
        path: testInfo.outputPath(`mail-import-rolled-back-${width}.png`),
      });
    });

    test(`finds and reopens an unfinished import beyond an empty page and a retry (${width}px)`, async ({
      page,
    }, testInfo) => {
      const pageErrors: string[] = [];
      page.on('pageerror', (error) => pageErrors.push(error.message));
      const content = Buffer.from(
        'From: sender@example.test\r\nTo: archive@example.test\r\nSubject: Historical\r\n\r\nA pending message.'
      );
      const unfinished: ImportJob = {
        id: 'older-import',
        target_link_id: 'archive-inbox',
        state: 'paused',
        created_at: '2026-10-01T12:00:00Z',
        updated_at: '2026-10-01T12:00:00Z',
        fallback_received_at: '2026-10-01T12:00:00Z',
        entries: [
          {
            entry: {
              key: 'pending-message',
              filename: 'historical.eml',
              sha256: createHash('sha256').update(content).digest('hex'),
              size: content.length,
              is_read: true,
              is_starred: false,
            },
            state: 'pending',
            deleted: false,
            already_present: false,
          },
        ],
        counts: {
          pending: 1,
          imported: 0,
          already_present: 0,
          failed: 0,
          total: 1,
          total_bytes: content.length,
          imported_bytes: 0,
        },
      };
      const recent: ImportJob = {
        ...unfinished,
        id: 'recent-import',
        state: 'completed',
        created_at: '2026-12-14T12:00:00Z',
        updated_at: '2026-12-14T12:00:00Z',
        entries: [
          {
            ...unfinished.entries[0],
            state: 'imported',
            message_id: 'recent-message',
            thread_id: 'recent-thread',
          },
        ],
        counts: {
          ...unfinished.counts,
          pending: 0,
          imported: 1,
          already_present: 0,
          imported_bytes: content.length,
        },
      };
      let failOlderPage = true;
      const writes: string[] = [];
      await page.route('**/email/imports**', async (route) => {
        const request = route.request();
        const url = new URL(request.url());
        if (request.method() !== 'GET') {
          writes.push(request.method());
          await route.fulfill({ status: 405 });
          return;
        }
        if (url.pathname === '/email/imports/older-import') {
          await route.fulfill({ json: unfinished });
          return;
        }
        if (url.pathname !== '/email/imports') {
          await route.fulfill({ status: 404 });
          return;
        }
        const cursor = url.searchParams.get('cursor');
        if (cursor === null) {
          await route.fulfill({
            json: { jobs: [recent], next_cursor: 'empty-page' },
          });
          return;
        }
        if (cursor === 'empty-page') {
          await route.fulfill({
            json: { jobs: [], next_cursor: 'older-page' },
          });
          return;
        }
        if (cursor === 'older-page' && failOlderPage) {
          failOlderPage = false;
          await route.fulfill({ status: 503 });
          return;
        }
        if (cursor === 'older-page') {
          await route.fulfill({
            json: { jobs: [unfinished], next_cursor: null },
          });
          return;
        }
        await route.fulfill({ status: 400 });
      });
      await openFixture(page, width, 844);
      if (width < 600)
        await page.getByRole('button', { name: 'Show navigation' }).click();
      await page.getByRole('button', { name: 'Email', exact: true }).click();
      const imports = page.getByRole('button', {
        name: 'View import',
        exact: true,
      });
      const more = page.getByRole('button', {
        name: 'Load older imports',
        exact: true,
      });
      await expect(imports).toHaveCount(1);
      const emptyPage = page.waitForResponse(
        (response) =>
          new URL(response.url()).searchParams.get('cursor') === 'empty-page'
      );
      await more.click();
      await emptyPage;
      await expect(more).toBeEnabled();
      await expect(imports).toHaveCount(1);
      await more.click();
      await expect(
        page.getByText(
          'Could not load older imports. Previously loaded results are kept.'
        )
      ).toBeVisible();
      await expect(imports).toHaveCount(1);
      await page
        .getByRole('button', { name: 'Retry older imports', exact: true })
        .click();
      await expect(imports).toHaveCount(2);
      await expect(more).toHaveCount(0);
      await imports.last().click();
      await expect(
        page
          .getByRole('region', { name: 'Import files and results' })
          .getByText('historical.eml', { exact: true })
      ).toBeVisible();
      await expect(
        page.getByRole('button', {
          name: 'Continue with 0 messages',
          exact: true,
        })
      ).toBeDisabled();
      await page.locator('input[type="file"]').setInputFiles({
        name: 'renamed.eml',
        mimeType: 'message/rfc822',
        buffer: content,
      });
      await expect(
        page.getByRole('button', {
          name: 'Continue with 1 message',
          exact: true,
        })
      ).toBeEnabled();
      await expect(imports).toHaveCount(2);
      expect(writes).toEqual([]);
      expect(
        await page.evaluate(
          () => document.documentElement.scrollWidth <= window.innerWidth
        )
      ).toBe(true);
      await page.screenshot({
        path: testInfo.outputPath(`mail-import-history-${width}.png`),
      });
      expect(pageErrors).toEqual([]);
    });
  });
}

for (const theme of ['dark', 'light']) {
  test(`keeps typing in launcher search through rollover and focus changes in ${theme} mode`, async ({
    page,
    baseURL,
  }, info) => {
    await page.route('**/*', (route) => {
      const request = route.request();
      const origin = new URL(request.url()).origin;
      return request.method() === 'GET' && origin === baseURL
        ? route.continue()
        : route.abort();
    });
    await openFixture(page, 1440, 900, `${fixture}?launcher&theme=${theme}`);

    const workspace = page.locator('[data-launcher-fixture]');
    await expect(workspace).toHaveAttribute('data-launcher-fixture', 'false');
    await expect(page.locator('html')).toHaveAttribute(
      'data-theme-light',
      String(theme === 'light')
    );
    const dialog = page.getByRole('dialog', { name: 'Create New' });
    const search = dialog.getByRole('textbox', {
      name: 'Search create options',
    });

    // Use real key rollover: D goes down before C comes up.
    await page.keyboard.down('c');
    await page.keyboard.down('d');
    await page.keyboard.up('c');
    await page.keyboard.up('d');
    await expect(workspace).toHaveAttribute('data-markdown-creates', '0');
    await expect(dialog).toBeVisible();
    await expect.soft(search).toHaveValue('d', { timeout: 1_000 });

    const toggle = dialog.getByRole('switch', { name: /Search mode/i });
    await toggle.focus();
    await expect(toggle).toBeFocused();
    await page.keyboard.press('o');
    await page.keyboard.press('c');
    await expect.soft(search).toHaveValue('doc', { timeout: 1_000 });

    await dialog.focus();
    await expect(dialog).toBeFocused();
    for (const key of ['u', 'm', 'e', 'n', 't']) {
      await page.keyboard.press(key);
    }
    await expect.soft(search).toHaveValue('document', { timeout: 1_000 });
    await expect.soft(search).toBeFocused({ timeout: 1_000 });
    await expect
      .soft(dialog.getByRole('option', { name: /^Document\b/ }))
      .toBeVisible({ timeout: 1_000 });
    await expect(workspace).toHaveAttribute('data-markdown-creates', '0');
    await page.screenshot({
      path: info.outputPath(`launcher-${theme}-search-keys.png`),
      animations: 'disabled',
    });

    await page.keyboard.press('Escape');
    await expect(dialog).toBeHidden();
    await page.keyboard.press('c');
    await expect(search).toBeFocused();
    await page.keyboard.press('/');
    await expect(search).toHaveCount(0);
    await page.keyboard.press('d');
    await expect(workspace).toHaveAttribute('data-markdown-creates', '1');
  });

  for (const flags of ['off', 'on', 'late']) {
    test(`opens one usable launcher with C in ${theme} mode (flags ${flags})`, async ({
      page,
    }, info) => {
      const flagsResponse = Promise.withResolvers<void>();
      const layoutResponse = Promise.withResolvers<void>();
      await routeFlagPig(
        page,
        { 'enable-carousel-create-menu': flags !== 'off' },
        flags === 'late' ? { after: flagsResponse.promise } : {}
      );
      // Keep the old first-open chunks pending. The fixed launcher can render
      // without either request. When flags arrive during the first open,
      // keep the current menu and apply the new layout on the next open.
      const delayedLayout =
        flags === 'off' ? 'DetailsLauncher' : 'CarouselLauncher';
      const layoutRequest = new RegExp(
        `/${delayedLayout}(?:-[^/]+)?\\.[jt]sx?(?:\\?|$)`
      );
      await page.route(layoutRequest, async (route) => {
        await layoutResponse.promise;
        await route.continue();
      });

      try {
        await openFixture(
          page,
          1440,
          900,
          `${fixture}?launcher&theme=${theme}`
        );
        const workspace = page.locator('[data-launcher-fixture]');
        await expect(workspace).toHaveAttribute(
          'data-launcher-fixture',
          flags === 'late' ? 'pending' : String(flags === 'on')
        );
        await expect(page.locator('html')).toHaveAttribute(
          'data-theme-light',
          String(theme === 'light')
        );
        const dialog = page.getByRole('dialog', { name: 'Create New' });
        await expect(dialog).toBeHidden();
        const search = dialog.getByRole('textbox', {
          name: 'Search create options',
        });
        const details = dialog.getByRole('listbox', { name: 'Create options' });
        const carousel = dialog.getByRole('button', {
          name: 'Next create option',
        });
        const pane = '.create-menu-pane';
        const fallback = '[data-launcher-fallback], [aria-busy="true"]';

        await page.evaluate(
          ({ pane, fallback }) => {
            const root = document.documentElement;
            const sample = () => {
              const count = document.querySelectorAll(pane).length;
              root.dataset.launcherMaxPanes = String(
                Math.max(count, Number(root.dataset.launcherMaxPanes ?? 0))
              );
              if (document.querySelector(fallback)) {
                root.dataset.launcherSawFallback = 'true';
              }
            };
            new MutationObserver(sample).observe(document.body, {
              childList: true,
              subtree: true,
            });
            sample();
          },
          { pane, fallback }
        );

        await page.keyboard.press('c');
        await expect(dialog).toBeVisible();
        if (flags === 'late') {
          await expect(details).toBeVisible();
          await search.evaluate((input) => {
            input.setAttribute('data-first-launcher-input', '');
          });
        }
        await page.screenshot({
          path: info.outputPath(`launcher-${theme}-${flags}-first-open.png`),
          animations: 'disabled',
        });
        await expect
          .soft(dialog.locator(pane))
          .toHaveCount(1, { timeout: 1_000 });
        await expect
          .soft(dialog.locator(fallback))
          .toHaveCount(0, { timeout: 1_000 });
        await expect.soft(search).toBeFocused({ timeout: 1_000 });
        await expect
          .soft(flags === 'on' ? carousel : details)
          .toBeVisible({ timeout: 1_000 });
        await page.keyboard.type('document');
        await expect.soft(search).toHaveValue('document', { timeout: 1_000 });
        await expect
          .soft(
            flags === 'on'
              ? dialog.getByRole('button', { name: 'Create Document' })
              : details.getByRole('option', { name: /^Document\b/ })
          )
          .toBeVisible({ timeout: 1_000 });
        if (flags === 'late') {
          const change = Promise.race([
            page.waitForRequest(layoutRequest),
            page.locator('[data-launcher-fixture="true"]').waitFor({
              state: 'attached',
            }),
          ]);
          flagsResponse.resolve();
          await change;
          await page.screenshot({
            path: info.outputPath(`launcher-${theme}-late-flags-arrived.png`),
            animations: 'disabled',
          });
          await expect
            .soft(dialog.locator(pane))
            .toHaveCount(1, { timeout: 1_000 });
          await expect
            .soft(dialog.locator(fallback))
            .toHaveCount(0, { timeout: 1_000 });
          layoutResponse.resolve();
          await expect(workspace).toHaveAttribute(
            'data-launcher-fixture',
            'true'
          );
          await expect.soft(details).toBeVisible({ timeout: 1_000 });
          await expect.soft(carousel).toBeHidden({ timeout: 1_000 });
          const firstInput = dialog.locator('[data-first-launcher-input]');
          await expect.soft(firstInput).toBeFocused({ timeout: 1_000 });
          await expect
            .soft(firstInput)
            .toHaveValue('document', { timeout: 1_000 });
        } else {
          layoutResponse.resolve();
          await expect(flags === 'off' ? details : carousel).toBeVisible();
        }

        await page.keyboard.press('Escape');
        await expect(page.locator(pane)).toHaveCount(0);
        if (flags === 'late') {
          await page.keyboard.press('c');
          await expect(carousel).toBeVisible();
          await expect(search).toBeFocused();
          await expect(search).toHaveValue('');
          await page.screenshot({
            path: info.outputPath(`launcher-${theme}-late-reopen.png`),
            animations: 'disabled',
          });
          await page.keyboard.press('Escape');
          await expect(page.locator(pane)).toHaveCount(0);
        }
        await expect(page.locator('html')).toHaveAttribute(
          'data-launcher-max-panes',
          '1'
        );
        expect(
          await page.locator('html').getAttribute('data-launcher-saw-fallback')
        ).toBeNull();
      } finally {
        flagsResponse.resolve();
        layoutResponse.resolve();
      }
    });
  }
}
