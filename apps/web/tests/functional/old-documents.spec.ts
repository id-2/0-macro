import { randomUUID } from 'node:crypto';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { type Browser, expect, test } from '@playwright/test';
import {
  DESKTOP,
  Person,
  savedSnapshot,
  saveSnapshot,
  startSyncWorker,
  stopSyncWorker,
} from './document-collaboration/people';

// Documents written by earlier versions of the app, opened by this one through
// the built sync worker. See services/sync_service/README.md to run it.
//
// To add a sample from another version, copy this file and the
// document-collaboration folder into a checkout of it, add the folder's page to
// tests/functional/vite.config.ts there, and run the first test with
// ROX_WRITE_DOCUMENT_SAMPLE set to the new file's path.
test.skip(
  process.env.ROX_SYNC_WORKER_E2E !== '1',
  'Needs the built sync worker: set ROX_SYNC_WORKER_E2E=1'
);

test.beforeAll(startSyncWorker);
test.afterAll(stopSyncWorker);

const SAMPLES = fileURLToPath(
  new URL('./document-collaboration/samples/', import.meta.url)
);
type Content = ReturnType<Window['documentTest']['readSample']>;
type Sample = { snapshot: string; content: Content };

const people: Person[] = [];
test.afterEach(async () => {
  await Promise.all(people.splice(0).map((person) => person.leave()));
});

async function join(browser: Browser, name: string, documentId: string) {
  const person = await Person.join(browser, name, documentId, DESKTOP);
  people.push(person);
  await expect(person.editor).toBeEditable({ timeout: 30_000 });
  return person;
}

const read = (person: Person) =>
  person.page.evaluate(() => window.documentTest.readSample());

test('writes a sample of this version', async ({ browser }) => {
  const path = process.env.ROX_WRITE_DOCUMENT_SAMPLE;
  test.skip(!path, 'Set ROX_WRITE_DOCUMENT_SAMPLE to the file to write');
  if (!path) return;
  const documentId = randomUUID();
  const ann = await join(browser, 'ann', documentId);
  await expect(ann.page.getByTestId('sync-status')).toHaveText('Connected');
  await ann.editor.click();
  await ann.page.evaluate(() => window.documentTest.writeSample());
  const content = await read(ann);
  // Another person's editor has it once the worker does.
  const ben = await join(browser, 'ben', documentId);
  await expect.poll(() => read(ben), { timeout: 20_000 }).toEqual(content);
  const snapshot = (await savedSnapshot(documentId)).toString('base64');
  writeFileSync(path, `${JSON.stringify({ snapshot, content }, null, 2)}\n`);
});

for (const file of readdirSync(SAMPLES)) {
  test(`opens and edits a document from ${file.replace('.json', '')}`, async ({
    browser,
  }) => {
    const sample: Sample = JSON.parse(readFileSync(SAMPLES + file, 'utf8'));
    const documentId = randomUUID();
    await saveSnapshot(documentId, Buffer.from(sample.snapshot, 'base64'));
    const ann = await join(browser, 'ann', documentId);
    await expect
      .poll(() => read(ann), { timeout: 20_000 })
      .toEqual(sample.content);

    await expect(
      ann.editor.getByRole('heading', { name: 'Project plan' })
    ).toBeVisible();
    await expect(ann.editor.getByRole('table')).toContainText('Apples');
    for (const text of ['const total = 1 + 2;', 'Dec 24', 'No Access'])
      await expect(ann.editor).toContainText(text);

    await ann.typeAfter('Nested item', ' edited');
    const edited: Content = {
      ...sample.content,
      rows: sample.content.rows.map((row) =>
        row.text === 'Nested item'
          ? { ...row, text: 'Nested item edited' }
          : row
      ),
    };
    const ben = await join(browser, 'ben', documentId);
    for (const person of [ann, ben])
      await expect
        .poll(() => read(person), { message: person.name, timeout: 20_000 })
        .toEqual(edited);
    await ann.open();
    await expect.poll(() => read(ann), { timeout: 20_000 }).toEqual(edited);
  });
}
