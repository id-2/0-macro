import { execFileSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import {
  type AddressInfo,
  connect,
  createServer,
  type Server,
  type Socket,
} from 'node:net';
import {
  type Browser,
  type BrowserContext,
  expect,
  type Page,
  test,
} from '@playwright/test';
import { LoroDoc } from 'loro-crdt';
import type { BlockSummary } from './document-collaboration/fixture';

// Two browser profiles, each with its own signed identity, editing one document
// through the built sync worker. See services/sync_service/README.md to run it.
// The worker is a separate build, so the ordinary functional run skips this.
test.skip(
  process.env.ROX_SYNC_WORKER_E2E !== '1',
  'Needs the built sync worker: set ROX_SYNC_WORKER_E2E=1'
);

type Access = 'edit' | 'view';

/**
 * The part of the sync service's test harness used here. Its packages are
 * installed by that service, not by the web app, so its own types stay out of
 * this project's type check.
 */
type SyncHarness = {
  setupMiniflare: () => Promise<{
    ready: Promise<URL>;
    dispose: () => Promise<void>;
  }>;
  getTokenForDocument: (
    documentId: string,
    userId: string,
    access: Access
  ) => string;
};
const SYNC_HARNESS: string =
  '../../../../services/sync_service/tests/worker.mjs';

const DESKTOP = { width: 1440, height: 900 };
const NARROW = { width: 390, height: 844 };
// The worker accepts pages from localhost on its development port ranges only.
const PAGE_ORIGIN = `http://localhost:${process.env.FUNCTIONAL_TEST_PORT}`;

let worker: Awaited<ReturnType<SyncHarness['setupMiniflare']>>;
let workerUrl: URL;
let tokenFor: SyncHarness['getTokenForDocument'];

test.beforeAll(async () => {
  if (!process.env.FUNCTIONAL_TEST_PORT)
    throw new Error('Set FUNCTIONAL_TEST_PORT to a port in 3000-3999');
  const sync: SyncHarness = await import(SYNC_HARNESS);
  tokenFor = sync.getTokenForDocument;
  worker = await sync.setupMiniflare();
  workerUrl = await worker.ready;
});
test.afterAll(async () => {
  await worker?.dispose();
});

/** A TCP hop between one browser and the worker, so its link can be cut. */
class Link {
  private readonly sockets = new Set<Socket>();
  private readonly server: Server;
  private cut = false;
  connections = 0;

  constructor() {
    this.server = createServer((client) => {
      if (this.cut) {
        client.destroy();
        return;
      }
      this.connections += 1;
      const upstream = connect(Number(workerUrl.port), workerUrl.hostname);
      for (const [from, to] of [
        [client, upstream],
        [upstream, client],
      ]) {
        this.sockets.add(from);
        from.pipe(to);
        from.on('error', () => to.destroy());
        from.on('close', () => {
          this.sockets.delete(from);
          to.destroy();
        });
      }
    });
  }

  async open() {
    await new Promise<void>((resolve) =>
      this.server.listen(0, '127.0.0.1', resolve)
    );
    return (this.server.address() as AddressInfo).port;
  }

  disconnect() {
    this.cut = true;
    for (const socket of this.sockets) socket.destroy();
  }

  reconnect() {
    this.cut = false;
  }

  close() {
    this.disconnect();
    this.server.close();
  }
}

class Person {
  access: Access = 'edit';
  readonly link = new Link();

  private constructor(
    readonly name: string,
    readonly documentId: string,
    readonly context: BrowserContext,
    readonly page: Page
  ) {}

  static async join(
    browser: Browser,
    name: string,
    documentId: string,
    viewport: { width: number; height: number }
  ) {
    const context = await browser.newContext({
      viewport,
      permissions: ['clipboard-read', 'clipboard-write'],
    });
    const person = new Person(
      name,
      documentId,
      context,
      await context.newPage()
    );
    const port = await person.link.open();
    // Only the fixture and this person's link are reachable.
    await context.route('**/__macro_dev/**', (route) => route.abort());
    await context.route('https://**', (route) => route.abort());
    // History reads the document over HTTP, with a token from the storage service.
    await context.route('**/documents/permissions_token/*', (route) =>
      route.fulfill({
        json: { token: tokenFor(documentId, name, person.access) },
      })
    );
    await context.route(`**/sync/document/${documentId}/*`, async (route) => {
      const { pathname } = new URL(route.request().url());
      const path = pathname.slice(pathname.indexOf('/document/'));
      await route.fulfill({
        response: await route.fetch({ url: new URL(path, workerUrl).href }),
      });
    });
    // The app defaults to Russian independently of the browser locale.
    await context.addInitScript(() =>
      localStorage.setItem('interface-language-v1', 'en')
    );
    await context.exposeFunction(
      'syncUrl',
      () =>
        `ws://127.0.0.1:${port}/document/${documentId}/connect?token=${tokenFor(documentId, name, person.access)}`
    );
    await person.open();
    return person;
  }

  async open() {
    await this.page.goto(
      `${PAGE_ORIGIN}/tests/functional/document-collaboration/index.html?document=${this.documentId}&access=${this.access}`
    );
  }

  get editor() {
    return this.page.getByRole('textbox', {
      name: 'Document content',
      exact: true,
    });
  }

  get notice() {
    return this.page.getByRole('complementary');
  }

  blocks() {
    return this.page.evaluate(() => window.documentTest.blocks());
  }

  stored() {
    return this.page.evaluate(() => window.documentTest.stored());
  }

  savedLocally() {
    return this.page.evaluate(() => window.documentTest.savedLocally());
  }

  async placeCaret(text: string) {
    await this.editor.getByText(text, { exact: true }).click();
    await this.page.keyboard.press('End');
    // The editor adopts the browser's caret after the key press returns.
    await expect
      .poll(() => this.page.evaluate(() => window.documentTest.selected()))
      .toEqual({ block: text, from: text.length, to: text.length });
  }

  async replaceText(text: string, replacement: string) {
    await this.placeCaret(text);
    await this.page.keyboard.press('Shift+Home');
    await expect
      .poll(() => this.page.evaluate(() => window.documentTest.selected()))
      .toEqual({ block: text, from: text.length, to: 0 });
    await this.page.keyboard.insertText(replacement);
  }

  async typeAfter(text: string, addition: string) {
    await this.placeCaret(text);
    await this.page.keyboard.insertText(addition);
  }

  async disconnect() {
    this.link.disconnect();
    await expect(this.page.getByTestId('sync-status')).not.toHaveText(
      'Connected'
    );
  }

  async reconnect() {
    this.link.reconnect();
    await expect(this.page.getByTestId('sync-status')).toHaveText('Connected', {
      timeout: 20_000,
    });
  }

  async leave() {
    await this.context.close();
    this.link.close();
  }
}

/** What the worker saved, read by an identity that has never opened an editor. */
async function savedState(documentId: string) {
  const url = new URL(`/document/${documentId}/state`, workerUrl);
  const response = await fetch(url, {
    headers: {
      authorization: `Bearer ${tokenFor(documentId, 'auditor', 'view')}`,
    },
  });
  expect(response.status).toBe(200);
  const doc = new LoroDoc();
  const { snapshot } = (await response.json()) as { snapshot: string };
  doc.import(Buffer.from(snapshot, 'base64'));
  return doc.getMap('root').toJSON();
}

const block = (
  depth: number,
  text: string,
  metadata: Partial<BlockSummary> = {}
): BlockSummary => ({ depth, text, fields: {}, notes: [], ...metadata });

/** Both editors, both replicas and the saved document hold the same content. */
async function expectConverged(people: Person[], expected: BlockSummary[]) {
  for (const person of people)
    await expect
      .poll(() => person.blocks(), { message: person.name, timeout: 20_000 })
      .toEqual(expected);
  await expect(async () => {
    const saved = await savedState(people[0].documentId);
    for (const person of people) expect(await person.stored()).toEqual(saved);
  }).toPass({ timeout: 20_000 });
}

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
