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
  process.env.ROX_SYNC_WORKER_E2E !== '1',
  'Needs the built sync worker: set ROX_SYNC_WORKER_E2E=1'
);
test.describe.configure({ mode: 'serial' });
test.beforeAll(startSyncWorker);
test.afterAll(stopSyncWorker);

const BLOCKS = 1_000;
const KEYS = 200;
const KEY_GAP_MS = 80;
const TARGET = 'Block 500 holds a sentence of ordinary length.';

/** Times each key from its input event to the frame that shows it. */
const recordKeys = (page: Page) =>
  page.evaluate(() => {
    const keys: { at: number; ms: number }[] = [];
    Object.assign(window, { keys });
    window.addEventListener(
      'keydown',
      (event) =>
        requestAnimationFrame(() => {
          const { port1, port2 } = new MessageChannel();
          port1.onmessage = () =>
            keys.push({
              at: performance.timeOrigin + event.timeStamp,
              ms: performance.now() - event.timeStamp,
            });
          port2.postMessage(undefined);
        }),
      { capture: true }
    );
  });
const keysOf = (page: Page) =>
  page.evaluate(
    () => (window as unknown as { keys: { at: number; ms: number }[] }).keys
  );

/** Times when each typed character first shows in the target block. */
const recordArrivals = (page: Page, target: string) =>
  page.evaluate((text) => {
    const arrivals: number[] = [];
    Object.assign(window, { arrivals });
    const paragraph = [...document.querySelectorAll('p')].find(
      (p) => p.textContent === text
    );
    const parent = paragraph?.parentElement;
    if (!parent) throw new Error('target block is not on the page');
    const index = [...parent.children].indexOf(paragraph);
    new MutationObserver(() => {
      const length = parent.children[index].textContent?.length ?? 0;
      while (arrivals.length < length - text.length)
        arrivals.push(performance.timeOrigin + performance.now());
    }).observe(parent, { subtree: true, childList: true, characterData: true });
  }, target);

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
    await expect(ann.editor).toBeEditable({ timeout: 30_000 });
    await paste(ann, BLOCKS);
    const ben = await Person.join(browser, 'ben', documentId, DESKTOP);
    await expect
      .poll(() => ben.editor.getByText(/^Block \d+ holds/).count(), {
        timeout: 60_000,
      })
      .toBe(BLOCKS);
    ann.link.delayMs = delayMs;
    ben.link.delayMs = delayMs;

    await ann.placeCaret(TARGET);
    await recordArrivals(ben.page, TARGET);
    await recordKeys(ann.page);
    await type(ann.page);
    await expect
      .poll(() =>
        ben.page.evaluate(
          () => (window as unknown as { arrivals: number[] }).arrivals.length
        )
      )
      .toBe(KEYS);
    const keys = await keysOf(ann.page);
    expect(keys).toHaveLength(KEYS);
    const arrivals = await ben.page.evaluate(
      () => (window as unknown as { arrivals: number[] }).arrivals
    );
    const result = {
      delayMs,
      cpus: cpus().length,
      typing: summary(keys.map((key) => key.ms)),
      remoteEdit: summary(arrivals.map((at, n) => at - keys[n].at)),
    };
    console.log(`PERF ${JSON.stringify(result)}`);
    await testInfo.attach('document-performance', {
      contentType: 'application/json',
      body: JSON.stringify(result),
    });
    await ann.leave();
    await ben.leave();
  });
}
