import { randomUUID } from 'node:crypto';
import { cpus } from 'node:os';
import { expect, type Page, test } from '@playwright/test';
import {
  DESKTOP,
  Person,
  startSyncWorker,
  stopSyncWorker,
} from './document-collaboration/people';
import { summary } from './timings';

// Records p95 for typing and for remote edits. Targets, how to run and results:
// apps/web/docs/document-performance.md.
test.skip(
  process.env.ROX_DOCUMENT_PERF !== '1' ||
    process.env.ROX_SYNC_WORKER_E2E !== '1',
  'Needs an idle machine and the built sync worker: set ROX_DOCUMENT_PERF=1 and ROX_SYNC_WORKER_E2E=1'
);
test.describe.configure({ mode: 'serial' });
test.beforeAll(startSyncWorker);
test.afterAll(stopSyncWorker);

const people: Person[] = [];
test.afterEach(async () => {
  await Promise.all(people.splice(0).map((person) => person.leave()));
});

const BLOCKS = 1_000;
const KEYS = 200;
const KEY_GAP_MS = 80;
const TARGET = 'Block 500 holds a sentence of ordinary length.';

/** Records when each key is pressed. */
const recordKeys = (page: Page) =>
  page.evaluate(() => {
    const keys: number[] = [];
    Object.assign(window, { keys });
    window.addEventListener(
      'keydown',
      (event) => keys.push(performance.timeOrigin + event.timeStamp),
      { capture: true }
    );
  });
const keysOf = (page: Page) =>
  page.evaluate(() => (window as unknown as { keys: number[] }).keys);

/** Records the first frame that shows each character typed in a block. */
const recordShown = (page: Page, target: string) =>
  page.evaluate((text) => {
    const shown: number[] = [];
    Object.assign(window, { shown });
    const paragraph = [...document.querySelectorAll('p')].find(
      (p) => p.textContent === text
    );
    const parent = paragraph?.parentElement;
    if (!parent) throw new Error('target block is not on the page');
    const index = [...parent.children].indexOf(paragraph);
    const typed = () =>
      (parent.children[index].textContent?.length ?? 0) - text.length;
    let seen = 0;
    new MutationObserver(() => {
      const first = seen;
      seen = Math.max(seen, typed());
      const last = seen;
      if (first === last) return;
      requestAnimationFrame(() => {
        const { port1, port2 } = new MessageChannel();
        port1.onmessage = () => {
          const at = performance.timeOrigin + performance.now();
          for (let n = first; n < last; n += 1) shown.push(at);
        };
        port2.postMessage(undefined);
      });
    }).observe(parent, { subtree: true, childList: true, characterData: true });
  }, target);
const shownOf = (page: Page) =>
  page.evaluate(() => (window as unknown as { shown: number[] }).shown);

/** A paste over 1,500 characters becomes a card, so this pastes in parts. */
const PASTE_BLOCKS = 25;

/** Fills the document the way a person would, by pasting paragraphs. */
async function paste(person: Person, count: number) {
  await person.editor.click();
  for (let first = 1; first <= count; first += PASTE_BLOCKS) {
    const text = Array.from(
      { length: PASTE_BLOCKS },
      (_, n) => `Block ${first + n} holds a sentence of ordinary length.`
    ).join('\n\n');
    await person.page.evaluate(
      (value) => navigator.clipboard.writeText(value),
      text
    );
    await person.page.keyboard.press('ControlOrMeta+v');
    const last = first + PASTE_BLOCKS - 1;
    await expect(
      person.editor.getByText(
        `Block ${last} holds a sentence of ordinary length.`,
        { exact: true }
      )
    ).toBeAttached();
    if (last < count) await person.page.keyboard.press('Enter');
  }
}

async function type(page: Page) {
  for (let n = 0; n < KEYS; n += 1) {
    await page.keyboard.press('x');
    await page.waitForTimeout(KEY_GAP_MS);
  }
}

for (const delayMs of [0, 50]) {
  test(`typing and remote edits, ${BLOCKS} blocks, ${delayMs} ms each way`, async ({
    browser,
  }, testInfo) => {
    test.setTimeout(240_000);
    const documentId = randomUUID();
    const ann = await Person.join(browser, 'ann', documentId, DESKTOP);
    people.push(ann);
    await expect(ann.editor).toBeEditable({ timeout: 30_000 });
    await paste(ann, BLOCKS);
    const ben = await Person.join(browser, 'ben', documentId, DESKTOP);
    people.push(ben);
    await expect
      .poll(() => ben.editor.getByText(/^Block \d+ holds/).count(), {
        timeout: 60_000,
      })
      .toBe(BLOCKS);
    ann.link.delayMs = delayMs;
    ben.link.delayMs = delayMs;

    await ann.placeCaret(TARGET);
    await recordShown(ann.page, TARGET);
    await recordShown(ben.page, TARGET);
    await recordKeys(ann.page);
    await type(ann.page);
    for (const person of [ann, ben])
      await expect
        .poll(async () => (await shownOf(person.page)).length)
        .toBe(KEYS);
    const keys = await keysOf(ann.page);
    expect(keys).toHaveLength(KEYS);
    const since = (shown: number[]) => shown.map((at, n) => at - keys[n]);
    const result = {
      delayMs,
      cpus: cpus().length,
      typing: summary(since(await shownOf(ann.page))),
      remoteEdit: summary(since(await shownOf(ben.page))),
    };
    console.log(`PERF ${JSON.stringify(result)}`);
    await testInfo.attach('document-performance', {
      contentType: 'application/json',
      body: JSON.stringify(result),
    });
  });
}
