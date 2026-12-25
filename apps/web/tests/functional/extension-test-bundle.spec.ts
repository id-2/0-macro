import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { expect, type Page, test } from '@playwright/test';

const fixture = '/tests/functional/extension-test-bundle/index.html';
const packageFile = (name: string) =>
  readFileSync(
    new URL(
      `../../../../extensions/testdata/rox.test-bundle/package/${name}`,
      import.meta.url
    ),
    'utf8'
  );
const manifest = JSON.parse(packageFile('rox-extension.json'));
const signedSource = packageFile('worker.js');

/** Answers what the server would, and counts the task reads the worker causes. */
async function openFixture(page: Page, workerSource = signedSource) {
  let taskReads = 0;
  await page.route('**/test-bundle/0.1.0', (route) =>
    route.fulfill({
      json: {
        manifest,
        workerSource,
        workerSha256: createHash('sha256').update(signedSource).digest('hex'),
      },
    })
  );
  await page.route('**/broker', (route) => {
    taskReads += 1;
    return route.fulfill({ json: { value: [{ id: 'task-1' }] } });
  });
  await page.goto(fixture);
  return { taskReads: () => taskReads };
}

const command = (page: Page) =>
  page.getByRole('button', { name: /^command_ping/ });

test('runs a signed package the build does not contain, until it is removed', async ({
  page,
}) => {
  const server = await openFixture(page);
  await expect(command(page)).toHaveCount(0);

  await page.getByRole('button', { name: 'Enable' }).click();
  await expect(command(page)).toHaveCount(1);
  expect(page.workers()).toHaveLength(0);

  await command(page).click();
  await expect(page.getByTestId('toasts')).toHaveText(
    'toast_ping_done {"marker":"bundle-1","count":1}'
  );
  expect(server.taskReads()).toBe(1);
  expect(page.workers()).toHaveLength(1);

  await page.getByRole('button', { name: 'Remove' }).click();
  await expect(command(page)).toHaveCount(0);
  await expect.poll(() => page.workers().length).toBe(0);
  await expect(page.getByTestId('health')).toBeEmpty();
  await expect(page.getByTestId('errors')).toBeEmpty();
});

test('starts no worker when the source differs from its digest', async ({
  page,
}) => {
  const server = await openFixture(page, `${signedSource}\n// changed`);
  await page.getByRole('button', { name: 'Enable' }).click();
  await command(page).click();
  await expect(page.getByTestId('health')).toHaveText('CHUNK_LOAD_FAILED');
  expect(page.workers()).toHaveLength(0);
  expect(server.taskReads()).toBe(0);
});
