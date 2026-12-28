import { cpus } from 'node:os';
import { expect, type Page, test } from '@playwright/test';
import { summary } from './timings';

// Records p95 for switching the view of loaded blocks. Targets, how to run and
// results: apps/web/docs/document-performance.md.
test.skip(
  process.env.ROX_DOCUMENT_PERF !== '1',
  'Takes a minute and needs an idle machine: set ROX_DOCUMENT_PERF=1'
);

const ROUNDS = 12;
/** A switch is over once the view has not changed for this long. */
const QUIET_MS = 150;

// Wide enough for every layout to be a tab.
test.use({ viewport: { width: 1600, height: 900 }, actionTimeout: 5_000 });

/** Starts timing the next switch: from the press on its tab to the first frame
 * drawn after the last change to the view. */
const recordSwitch = (page: Page) =>
  page.evaluate((quiet) => {
    const view = document.querySelector('[data-testid="view"]');
    if (!view) throw new Error('the views are not on the page');
    const switched = new Promise<number>((resolve) => {
      let start = 0;
      let timer = 0;
      const observer = new MutationObserver(() => {
        if (!start) return;
        clearTimeout(timer);
        requestAnimationFrame(() => {
          const { port1, port2 } = new MessageChannel();
          port1.onmessage = () => {
            const ms = performance.now() - start;
            clearTimeout(timer);
            timer = window.setTimeout(() => {
              observer.disconnect();
              resolve(ms);
            }, quiet);
          };
          port2.postMessage(undefined);
        });
      });
      observer.observe(view, {
        subtree: true,
        childList: true,
        attributes: true,
        characterData: true,
      });
      view.addEventListener(
        'pointerdown',
        (event) => {
          start = event.timeStamp;
        },
        { once: true, capture: true }
      );
    });
    Object.assign(window, { switched });
  }, QUIET_MS);
const switchTime = (page: Page) =>
  page.evaluate(
    () => (window as unknown as { switched: Promise<number> }).switched
  );

/** A fixed pseudo-random order, so each layout follows many others. */
function* shuffles(layouts: string[]) {
  let seed = 186;
  const random = () => {
    seed = (seed * 1_103_515_245 + 12_345) % 2_147_483_648;
    return seed / 2_147_483_648;
  };
  while (true)
    yield layouts
      .map((layout) => ({ layout, at: random() }))
      .toSorted((a, b) => a.at - b.at)
      .map(({ layout }) => layout);
}

test('switching the view of 1,000 loaded blocks', async ({
  page,
}, testInfo) => {
  test.setTimeout(240_000);
  // The app defaults to Russian independently of the browser locale.
  await page.addInitScript(() => {
    localStorage.setItem('interface-language-v1', 'en');
  });
  await page.routeWebSocket('**', (socket) => socket.close());
  await page.route('https://**/*', (route) => route.abort());
  await page.route('**/__macro_dev/**', (route) => route.abort());
  await page.goto('/tests/functional/block-views-performance/index.html');

  const tabs = page.getByRole('radiogroup', { name: 'View layout' });
  await expect(tabs).toBeVisible();
  const layouts = await tabs
    .getByRole('radio')
    .evaluateAll((radios) =>
      radios.map((radio) => (radio as HTMLInputElement).value)
    );
  expect(layouts).toContain('kanban');

  const times = new Map(layouts.map((layout) => [layout, [] as number[]]));
  let current = await page.getByTestId('layout').textContent();
  const orders = shuffles(layouts);
  // The first round loads and compiles each layout, so it is not counted.
  for (let round = 0; round <= ROUNDS; round += 1) {
    for (const layout of orders.next().value ?? []) {
      if (layout === current) continue;
      const box = await tabs
        .locator(`input[value="${layout}"]`)
        .locator('..')
        .boundingBox();
      if (!box) throw new Error(`no tab for ${layout}`);
      await recordSwitch(page);
      await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
      const ms = await switchTime(page);
      await expect(page.getByTestId('layout')).toHaveText(layout);
      if (round) times.get(layout)?.push(ms);
      current = layout;
    }
  }

  const result = {
    cpus: cpus().length,
    viewSwitch: summary([...times.values()].flat()),
    layouts: Object.fromEntries(
      [...times].map(([layout, samples]) => [layout, summary(samples)])
    ),
  };
  console.log(`PERF ${JSON.stringify(result)}`);
  await testInfo.attach('block-views-performance', {
    contentType: 'application/json',
    body: JSON.stringify(result),
  });
});
