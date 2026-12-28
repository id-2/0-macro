import { execFileSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { type Browser, expect, test } from '@playwright/test';
import {
  block,
  DESKTOP,
  expectConverged,
  NARROW,
  Person,
  startSyncWorker,
  stopSyncWorker,
} from './document-collaboration/people';

// Two browser profiles, each with its own signed identity, editing one document
// through the built sync worker. See services/sync_service/README.md to run it.
// The worker is a separate build, so the ordinary functional run skips this.
test.skip(
  process.env.ROX_SYNC_WORKER_E2E !== '1',
  'Needs the built sync worker: set ROX_SYNC_WORKER_E2E=1'
);

test.beforeAll(startSyncWorker);
test.afterAll(stopSyncWorker);

const people: Person[] = [];
test.afterEach(async ({ browserName: _ }, testInfo) => {
  await testInfo.attach('document-collaboration-evidence', {
    contentType: 'application/json',
    body: JSON.stringify({
      revision: execFileSync('git', ['rev-parse', 'HEAD'], {
        encoding: 'utf8',
      }).trim(),
      transport: 'WebSocket to the sync worker under Miniflare',
      connections: people.map(({ name, link }) => [name, link.connections]),
    }),
  });
  await Promise.all(people.splice(0).map((person) => person.leave()));
});

async function join(
  browser: Browser,
  name: string,
  documentId: string,
  viewport: { width: number; height: number }
) {
  const person = await Person.join(browser, name, documentId, viewport);
  people.push(person);
  return person;
}

const LIST = [block(0, 'Alpha'), block(0, 'Beta'), block(0, 'Gamma')];

/** Ann on a desktop and Ben on a narrow screen, with a three-item list open. */
async function openTogether(browser: Browser) {
  const documentId = randomUUID();
  const ann = await join(browser, 'ann', documentId, DESKTOP);
  await expect(ann.editor).toBeEditable({ timeout: 30_000 });
  await ann.editor.click();
  await ann.page.keyboard.type('- Alpha');
  for (const item of ['Beta', 'Gamma']) {
    await ann.page.keyboard.press('Enter');
    await ann.page.keyboard.type(item);
  }
  const ben = await join(browser, 'ben', documentId, NARROW);
  await expect(ben.editor).toBeEditable({ timeout: 30_000 });
  await expectConverged([ann, ben], LIST);
  return { ann, ben, documentId };
}

const setField = (person: Person, text: string, name: string, value: string) =>
  person.page.evaluate(
    ([text, name, value]) => window.documentTest.setField(text, name, value),
    [text, name, value] as const
  );
const addNote = (person: Person, text: string, id: string, body: string) =>
  person.page.evaluate(
    ([text, id, body]) => window.documentTest.addNote(text, id, body),
    [text, id, body] as const
  );

for (const offline of ['writer', 'mover'] as const) {
  test(`a list move, typing and metadata merge once when the ${offline} was offline`, async ({
    browser,
  }) => {
    const { ann, ben, documentId } = await openTogether(browser);
    const [writer, mover] = offline === 'writer' ? [ben, ann] : [ann, ben];
    const away = offline === 'writer' ? writer : mover;
    expect(await addNote(mover, 'Beta', 'note-1', 'Check this item')).toBe(
      true
    );
    const noted = LIST.map((row) =>
      row.text === 'Beta' ? { ...row, notes: ['Check this item'] } : row
    );
    await expectConverged([ann, ben], noted);

    await away.disconnect();
    await mover.placeCaret('Beta');
    await mover.page.keyboard.press('Tab');
    await writer.typeAfter('Beta', ' typed');
    expect(await setField(writer, 'Gamma', 'Status', 'open')).toBe(true);
    expect(await setField(mover, 'Gamma', 'Owner', 'mover')).toBe(true);
    await writer.typeAfter('Alpha', ' first');
    // Neither has seen the other's change yet.
    expect((await writer.blocks()).map((row) => row.depth)).toEqual([0, 0, 0]);
    expect((await mover.blocks()).map((row) => row.text)).toEqual([
      'Alpha',
      'Beta',
      'Gamma',
    ]);

    await away.reconnect();
    const merged = [
      block(0, 'Alpha first'),
      block(1, 'Beta typed', { notes: ['Check this item'] }),
      block(0, 'Gamma', { fields: { Status: 'open', Owner: 'mover' } }),
    ];
    await expectConverged([ann, ben], merged);

    await Promise.all([ann.open(), ben.open()]);
    const clean = await join(browser, 'ann', documentId, DESKTOP);
    await expectConverged([ann, ben, clean], merged);
  });
}

test('typing kept through a reload while offline arrives once', async ({
  browser,
}) => {
  const { ann, ben } = await openTogether(browser);
  // The page saves its document locally every five seconds. A reload replays
  // later typing over that copy.
  await expect
    .poll(async () => (await ben.savedLocally()).snapshot, { timeout: 20_000 })
    .toBe(true);
  await ben.disconnect();
  await ben.typeAfter('Gamma', ' offline');
  const local = [...LIST.slice(0, 2), block(0, 'Gamma offline')];
  await expect.poll(() => ben.blocks()).toEqual(local);
  // The write-ahead log is saved after the keystroke, not with it.
  await expect
    .poll(async () => (await ben.savedLocally()).undelivered)
    .toBeGreaterThan(0);
  await ben.open();
  await expect
    .poll(() => ben.blocks().catch(() => []), { timeout: 20_000 })
    .toEqual(local);
  await ann.typeAfter('Alpha', ' online');
  await ben.reconnect();
  await expectConverged(
    [ann, ben],
    [block(0, 'Alpha online'), block(0, 'Beta'), block(0, 'Gamma offline')]
  );
});

test('undo takes back only your own edit, and redo restores it', async ({
  browser,
}) => {
  const { ann, ben } = await openTogether(browser);
  await ann.typeAfter('Alpha', ' ann');
  await expectConverged([ann, ben], [block(0, 'Alpha ann'), ...LIST.slice(1)]);
  await ben.typeAfter('Gamma', ' ben');
  const both = [block(0, 'Alpha ann'), block(0, 'Beta'), block(0, 'Gamma ben')];
  await expectConverged([ann, ben], both);

  await ann.page.keyboard.press('ControlOrMeta+z');
  await expectConverged(
    [ann, ben],
    [block(0, 'Alpha'), block(0, 'Beta'), block(0, 'Gamma ben')]
  );
  await ann.page.keyboard.press('ControlOrMeta+Shift+z');
  await expectConverged([ann, ben], both);
});

test('text a move displaced is offered back when it cannot be merged safely', async ({
  browser,
}) => {
  const { ann, ben } = await openTogether(browser);
  await ben.disconnect();
  // A replacement deletes shared text, so it is not a provable insertion.
  await ben.replaceText('Beta', 'Rewritten');
  await ann.placeCaret('Beta');
  await ann.page.keyboard.press('Tab');
  await ben.reconnect();

  await expect(ben.notice).toContainText('Rewritten', { timeout: 20_000 });
  await expect(ben.notice).toContainText('Beta');
  await expect(ann.notice).toHaveCount(0);
  const moved = [block(0, 'Alpha'), block(1, 'Beta'), block(0, 'Gamma')];
  await expectConverged([ann, ben], moved);

  await ben.notice.getByRole('button', { name: 'Copy this version' }).click();
  expect(await ben.page.evaluate(() => navigator.clipboard.readText())).toBe(
    'Rewritten'
  );
  await ben.notice.getByRole('button', { name: 'Dismiss this copy' }).click();
  await expect(ben.notice).toHaveCount(0);
  await expectConverged([ann, ben], moved);
});

/**
 * A moment a second away from the edits on either side. Loro rounds an edit's
 * time to the nearest second, so it can be dated half a second ahead.
 */
async function momentBetweenEdits() {
  const start = Date.now();
  const at = start + 1_000;
  await expect.poll(() => Date.now()).toBeGreaterThan(at + 1_000);
  return at;
}

test('History shows the document before and after a merged move', async ({
  browser,
}) => {
  const { ann, ben } = await openTogether(browser);
  // Loro merges one replica's edits into one change, dated by its first edit,
  // while the gaps stay under 1,000 seconds. A reopened page is a new replica.
  await ann.open();
  await expectConverged([ann, ben], LIST);
  const before = await momentBetweenEdits();
  await ben.disconnect();
  await ben.typeAfter('Beta', ' typed');
  await ann.placeCaret('Beta');
  await ann.page.keyboard.press('Tab');
  await ben.reconnect();
  const merged = [block(0, 'Alpha'), block(1, 'Beta typed'), block(0, 'Gamma')];
  await expectConverged([ann, ben], merged);
  const after = await momentBetweenEdits();

  for (const person of [ann, ben]) {
    const preview = person.page.getByRole('region', {
      name: 'Version preview',
    });
    const showAt = (at: number) =>
      person.page.evaluate((ms) => window.documentTest.showHistory(ms), at);
    const lines = async () =>
      (await preview.innerText()).split(/\n+/).filter((line) => line.trim());

    await showAt(before);
    await expect.poll(lines).toEqual(['Alpha', 'Beta', 'Gamma']);
    await expect(preview.locator('li li')).toHaveCount(0);
    await showAt(after);
    await expect.poll(lines).toEqual(['Alpha', 'Beta typed', 'Gamma']);
    await expect(preview.locator('li li')).toHaveText('Beta typed');

    const sessions = person.page.getByRole('region', { name: 'Sessions' });
    await expect(sessions).toContainText('ann');
    await expect(sessions).toContainText('ben');
    await person.page.evaluate(() =>
      window.documentTest.showHistory(undefined)
    );
  }
  // Looking at an old version changes nothing.
  await expectConverged([ann, ben], merged);
});

test('losing write access stops the writes and keeps reading', async ({
  browser,
}) => {
  const { ann, ben, documentId } = await openTogether(browser);
  // The page still believes it may edit; the worker has to refuse.
  ben.access = 'view';
  await ben.disconnect();
  await ben.reconnect();
  await ben.typeAfter('Beta', ' refused');
  await expect
    .poll(async () => (await ben.blocks())[1].text)
    .toBe('Beta refused');
  await ann.typeAfter('Alpha', ' allowed');
  const allowed = [block(0, 'Alpha allowed'), ...LIST.slice(1)];
  await expect.poll(() => ann.blocks()).toEqual(allowed);
  await expect
    .poll(async () => (await ben.blocks())[0].text)
    .toBe('Alpha allowed');
  // The worker relayed Ann's later edit, so it has already seen Ben's.
  await expectConverged([ann], allowed);

  // Opened again as a reader on a clean profile.
  const reader = await join(browser, 'ben', documentId, NARROW);
  reader.access = 'view';
  await reader.open();
  await expect.poll(() => reader.blocks()).toEqual(allowed);
  await expect(reader.editor).not.toBeEditable();
});
