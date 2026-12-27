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
} from '@playwright/test';
import { InitializeFromSnapshotRequest } from '@rox-one/collaboration/sync-service/generated/schema';
import { LoroDoc } from 'loro-crdt';
import type { BlockSummary } from './fixture';

type Access = 'edit' | 'view' | 'owner';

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
  '../../../../../services/sync_service/tests/worker.mjs';

export const DESKTOP = { width: 1440, height: 900 };
export const NARROW = { width: 390, height: 844 };
// The worker accepts pages from localhost on its development port ranges only.
const PAGE_ORIGIN = `http://localhost:${process.env.FUNCTIONAL_TEST_PORT}`;

let worker: Awaited<ReturnType<SyncHarness['setupMiniflare']>>;
let workerUrl: URL;
let tokenFor: SyncHarness['getTokenForDocument'];

export async function startSyncWorker() {
  if (!process.env.FUNCTIONAL_TEST_PORT)
    throw new Error('Set FUNCTIONAL_TEST_PORT to a port in 3000-3999');
  const sync: SyncHarness = await import(SYNC_HARNESS);
  tokenFor = sync.getTokenForDocument;
  worker = await sync.setupMiniflare();
  workerUrl = await worker.ready;
}
export async function stopSyncWorker() {
  await worker?.dispose();
}

/** A TCP hop between one browser and the worker, so its link can be cut. */
class Link {
  private readonly sockets = new Set<Socket>();
  private readonly server: Server;
  private cut = false;
  connections = 0;
  /** Milliseconds each direction waits, to stand in for a real network. */
  delayMs = 0;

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
        from.on('data', (chunk) => {
          if (this.delayMs === 0) to.write(chunk);
          else setTimeout(() => to.destroyed || to.write(chunk), this.delayMs);
        });
        from.on('end', () => setTimeout(() => to.end(), this.delayMs));
        from.on('error', () => to.destroy());
        from.on('close', () => {
          this.sockets.delete(from);
          setTimeout(() => to.destroy(), this.cut ? 0 : this.delayMs);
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

export class Person {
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

/** The snapshot the worker saved, read by an identity that has never opened an editor. */
export async function savedSnapshot(documentId: string) {
  const url = new URL(`/document/${documentId}/state`, workerUrl);
  const response = await fetch(url, {
    headers: {
      authorization: `Bearer ${tokenFor(documentId, 'auditor', 'view')}`,
    },
  });
  expect(response.status).toBe(200);
  const { snapshot } = (await response.json()) as { snapshot: string };
  return Buffer.from(snapshot, 'base64');
}

async function savedState(documentId: string) {
  const doc = new LoroDoc();
  doc.import(await savedSnapshot(documentId));
  return doc.getMap('root').toJSON();
}

/** Gives the worker a document that already exists, as an import does. */
export async function saveSnapshot(documentId: string, snapshot: Uint8Array) {
  const url = new URL(`/document/${documentId}/initialize`, workerUrl);
  const response = await fetch(url, {
    method: 'POST',
    headers: {
      authorization: `Bearer ${tokenFor(documentId, 'importer', 'owner')}`,
      'content-type': 'application/octet-stream',
    },
    body: new Uint8Array(InitializeFromSnapshotRequest.encode({ snapshot })),
  });
  expect(response.status).toBe(200);
}

export const block = (
  depth: number,
  text: string,
  metadata: Partial<BlockSummary> = {}
): BlockSummary => ({ depth, text, fields: {}, notes: [], ...metadata });

/** Both editors, both replicas and the saved document hold the same content. */
export async function expectConverged(
  people: Person[],
  expected: BlockSummary[]
) {
  for (const person of people)
    await expect
      .poll(() => person.blocks(), { message: person.name, timeout: 20_000 })
      .toEqual(expected);
  await expect(async () => {
    const saved = await savedState(people[0].documentId);
    for (const person of people) expect(await person.stored()).toEqual(saved);
  }).toPass({ timeout: 20_000 });
}
