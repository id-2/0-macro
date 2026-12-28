/**
 * Times the editable canvas on a large scene with real browser input, and
 * checks that what was edited is what the server holds and what opens again.
 * See README.md for how to build the page and what each number means.
 *
 *   bun tests/engines/canvas-scale/measure.ts [--dist <folder>] [--runs 5]
 *     [--nodes 3000] [--chrome <path>] [--headed] [--label <name>] [--out <file>]
 */

import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { cpus, loadavg, platform, release, tmpdir, totalmem } from 'node:os';
import { extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { type CDPSession, chromium, type Page } from 'playwright-core';
import type { CanvasRecord } from './fixture';

const { values: options } = parseArgs({
  options: {
    dist: {
      type: 'string',
      default: fileURLToPath(new URL('./.dist-bench', import.meta.url)),
    },
    runs: { type: 'string', default: '5' },
    nodes: { type: 'string', default: '3000' },
    chrome: { type: 'string' },
    headed: { type: 'boolean', default: false },
    label: { type: 'string', default: '' },
    out: { type: 'string' },
    screenshots: { type: 'string' },
    verbose: { type: 'boolean', default: false },
  },
});

const VIEWPORT = { width: 1440, height: 900 };
/** The zoom a person reads and edits at: some fifty nodes on screen. */
const WORKING_SCALE = 0.5;
const GESTURE_MS = 2000;
/** One input event for every frame of a 120 Hz screen. */
const INPUT_EVERY_MS = 1000 / 120;
const REPEATS = 5;
/** Screen pixels a pan covers, half of them out and half back. */
const PAN = { x: 2880, y: 1440 };
/** Wheel units a zoom covers, half of them in and half back out. */
const ZOOM_WHEEL = 960;
const TYPED = 'Edited on the large board ';

/** What one gesture felt like: a sample for each frame and each input. */
type Samples = { frames: number[]; latencies: number[] };
type Run = {
  gestures: Record<string, Samples>;
  /** Milliseconds, several samples to a run where the step repeats. */
  steps: Record<string, number[]>;
  /** What was lost or changed on the way; empty when nothing was. */
  problems: string[];
};

declare global {
  interface Window {
    probe: { start: () => void; stop: () => Promise<Samples> };
  }
}

const MIME: Record<string, string> = {
  '.html': 'text/html',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.svg': 'image/svg+xml',
  '.wasm': 'application/wasm',
  '.woff2': 'font/woff2',
};

async function serve(folder: string) {
  const server = createServer((request, response) => {
    const { pathname } = new URL(request.url ?? '/', 'http://localhost');
    const file = join(
      folder,
      normalize(pathname === '/' ? '/index.html' : pathname)
    );
    try {
      const body = readFileSync(file);
      response.writeHead(200, {
        'content-type': MIME[extname(file)] ?? 'application/octet-stream',
      });
      response.end(body);
    } catch {
      response.writeHead(404).end();
    }
  });
  await new Promise<void>((resolve) =>
    server.listen(0, '127.0.0.1', () => resolve())
  );
  return {
    origin: `http://127.0.0.1:${(server.address() as AddressInfo).port}`,
    close: () => server.close(),
  };
}

const wait = (ms: number) =>
  new Promise<void>((resolve) => setTimeout(resolve, ms));

/** Installed in the page: frame times, and input to painted frame. */
function installProbe() {
  let samples: Samples | undefined;
  let last = 0;
  const frame = (now: number) => {
    if (!samples) return;
    if (last) samples.frames.push(now - last);
    last = now;
    requestAnimationFrame(frame);
  };
  const afterPaint = (run: () => void) =>
    requestAnimationFrame(() => {
      const channel = new MessageChannel();
      channel.port1.onmessage = run;
      channel.port2.postMessage(null);
    });
  for (const type of ['wheel', 'pointermove', 'pointerup', 'keydown'] as const)
    window.addEventListener(
      type,
      (event) => {
        const into = samples;
        if (!into) return;
        const at = event.timeStamp;
        afterPaint(() => into.latencies.push(performance.now() - at));
      },
      { capture: true, passive: true }
    );
  Object.assign(window, {
    probe: {
      start() {
        samples = { frames: [], latencies: [] };
        last = 0;
        requestAnimationFrame(frame);
      },
      stop: () =>
        new Promise<Samples>((resolve) =>
          // The last input is on screen two frames later.
          requestAnimationFrame(() =>
            afterPaint(() => {
              const done = samples!;
              samples = undefined;
              resolve(done);
            })
          )
        ),
    },
  });
}

async function record(page: Page, action: () => Promise<void>) {
  await page.evaluate(() => window.probe.start());
  await action();
  return page.evaluate(() => window.probe.stop());
}

/**
 * Send inputs on a clock, as a hand does. A browser hands a page that lags the
 * latest position once it is free, not every one on the way, so an input waits
 * until the page took the one before, and carries where the hand is by then.
 */
async function paced(
  send: (progress: number, passed: number) => Promise<unknown>
) {
  const start = performance.now();
  let progress = 0;
  while (progress < 1) {
    const next = Math.min(1, (performance.now() - start) / GESTURE_MS);
    await send(next, next - progress);
    progress = next;
    const due = Math.ceil((performance.now() - start) / INPUT_EVERY_MS + 0.01);
    await wait(Math.max(0, start + due * INPUT_EVERY_MS - performance.now()));
  }
}

const wheel = (cdp: CDPSession, x: number, y: number, ctrl = false) =>
  cdp.send('Input.dispatchMouseEvent', {
    type: 'mouseWheel',
    x: VIEWPORT.width / 2,
    y: VIEWPORT.height / 2,
    deltaX: x,
    deltaY: y,
    modifiers: ctrl ? 2 : 0,
  });

const mouse = (
  cdp: CDPSession,
  type: 'mousePressed' | 'mouseMoved' | 'mouseReleased',
  point: { x: number; y: number }
) =>
  cdp.send('Input.dispatchMouseEvent', {
    type,
    ...point,
    button: 'left',
    buttons: type === 'mouseReleased' ? 0 : 1,
    clickCount: type === 'mouseMoved' ? 0 : 1,
  });

type Point = { x: number; y: number };

/** Press, move out and back, or straight on, then release: the last is timed. */
async function drag(
  page: Page,
  cdp: CDPSession,
  from: Point,
  at: (progress: number) => Point
) {
  await cdp.send('Input.dispatchMouseEvent', { type: 'mouseMoved', ...from });
  await mouse(cdp, 'mousePressed', from);
  const moving = await record(page, () =>
    paced((progress) => mouse(cdp, 'mouseMoved', at(progress)))
  );
  const release = await record(page, async () => {
    await mouse(cdp, 'mouseReleased', at(1));
  });
  return { moving, release: release.latencies.at(-1)! };
}

async function look(page: Page, view: 'overview' | 'working', index = 0) {
  await page.evaluate(
    ([view, index, scale, viewport]) => {
      const { editor, nodeId } = window.canvasScale;
      if (!editor) throw new Error('No canvas');
      editor.fitScene(viewport);
      if (view === 'overview') return;
      editor.zoomAt({ x: 0, y: 0 }, scale);
      const world = { x: 0, y: 0 };
      let node = editor.document.items[nodeId(index)];
      while (node && node.type !== 'surface') {
        world.x += node.transform[4];
        world.y += node.transform[5];
        node = editor.document.items[node.placement.parentId];
      }
      const camera = editor.getCamera();
      editor.panBy({
        x: viewport.width / 2 - world.x * scale - camera.x,
        y: viewport.height / 2 - world.y * scale - camera.y,
      });
    },
    [view, index, WORKING_SCALE, VIEWPORT] as const
  );
  await settle(page);
}

/** Wait until the canvas has drawn what it still had to, and a little more. */
const settle = async (page: Page) => {
  const rest = () =>
    page.evaluate(
      () =>
        new Promise<void>((resolve) =>
          requestAnimationFrame(() =>
            requestAnimationFrame(() => setTimeout(resolve, 150))
          )
        )
    );
  await rest();
  await page.waitForFunction(
    () => !document.querySelector('[data-graphics-pending]')
  );
  await rest();
};

/** Where a node's middle is on screen. */
const middleOf = (page: Page, index: number) =>
  page.evaluate((index) => {
    const { nodeId } = window.canvasScale;
    const box = document
      .querySelector(`[data-graphics-item="${nodeId(index)}"]`)!
      .getBoundingClientRect();
    return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  }, index);

/** What differs between two records of the canvas, in a few words. */
function differences(name: string, a: CanvasRecord, b: CanvasRecord) {
  const ids = new Set([...Object.keys(a.items), ...Object.keys(b.items)]);
  const changed = [...ids].filter((id) => a.items[id] !== b.items[id]);
  return [
    ...(changed.length
      ? [`${name}: ${changed.length} items differ, first ${changed[0]}`]
      : []),
    ...(a.order.join() === b.order.join() ? [] : [`${name}: order differs`]),
  ];
}

const onScreen = (page: Page) =>
  page.evaluate(() => window.canvasScale.onScreen());
const onServer = (page: Page) =>
  page.evaluate(() => window.canvasScale.onServer());

const waitOpened = async (page: Page) => {
  await page.waitForFunction(
    () => window.canvasScale?.opened !== undefined,
    null,
    { timeout: 180_000 }
  );
  return page.evaluate(() => window.canvasScale.opened!);
};

async function measure(page: Page, cdp: CDPSession): Promise<Run> {
  const gestures: Run['gestures'] = {};
  const steps: Run['steps'] = {};
  const problems: string[] = [];
  const step = (name: string, ms: number) => {
    steps[name] = [...(steps[name] ?? []), ms];
    if (options.verbose) console.error(`${name}: ${Math.round(ms)} ms`);
  };

  step('open, first time', await waitOpened(page));
  const { nodes } = await page.evaluate(() => window.canvasScale.counts);
  const columns = 60;
  // A box in the middle of the board, with connectors, outside any group.
  const target = Math.floor(nodes / columns / 2) * columns + 26;
  // The Markdown card beside it.
  const card = target - 1;
  await settle(page);

  gestures['idle'] = await record(page, () => wait(500));
  for (const view of ['overview', 'working'] as const) {
    await look(page, view, target);
    gestures[`pan, ${view}`] = await record(page, () =>
      paced((progress, passed) => {
        const way = (progress < 0.5 ? 1 : -1) * passed;
        return wheel(cdp, way * PAN.x, way * PAN.y);
      })
    );
  }
  await look(page, 'overview');
  gestures['zoom, overview to working and back'] = await record(page, () =>
    paced((progress, passed) =>
      wheel(cdp, 0, (progress < 0.5 ? -1 : 1) * passed * ZOOM_WHEEL, true)
    )
  );

  for (const view of ['working', 'overview'] as const) {
    await look(page, view, target);
    const from = await middleOf(page, target);
    const before = await onScreen(page);
    const dragged = await drag(page, cdp, from, (progress) => ({
      x: from.x + 160 * progress,
      y: from.y + 60 * Math.sin(progress * Math.PI * 2) + 20 * progress,
    }));
    gestures[`drag one node, ${view}`] = dragged.moving;
    step('drop one node', dragged.release);
    const moved = differences('drag', before, await onScreen(page));
    if (!moved[0]?.startsWith('drag: 1 items'))
      problems.push(`dragging one node changed: ${moved.join('; ') || 'none'}`);
  }

  await look(page, 'overview');
  const corner = await page.evaluate((viewport) => {
    const { editor } = window.canvasScale;
    const camera = editor!.getCamera();
    return {
      // Just outside the first node, which starts at the scene's origin.
      from: { x: camera.x - 3, y: camera.y - 3 },
      to: {
        x: camera.x + 20 * 360 * camera.scale,
        y: Math.min(viewport.height, camera.y + 15 * 280 * camera.scale),
      },
    };
  }, VIEWPORT);
  const { from, to } = corner;
  const marquee = await drag(page, cdp, from, (progress) => ({
    x: from.x + (to.x - from.x) * progress,
    y: from.y + (to.y - from.y) * progress,
  }));
  gestures['select an area'] = marquee.moving;
  const selected = await page.evaluate(
    () => window.canvasScale.editor!.getSession().selectedIds.length
  );
  if (selected < Math.min(200, nodes / 20))
    problems.push(`the area selected ${selected} items`);
  const inside = await middleOf(page, 5);
  const many = await drag(page, cdp, inside, (progress) => ({
    x: inside.x + 40 * Math.sin(progress * Math.PI * 1.5),
    y: inside.y + 30 * progress,
  }));
  gestures['drag the selected area'] = many.moving;
  step('drop the selected area', many.release);

  const pressed = async (name: string, key: string) => {
    const { latencies } = await record(page, () => page.keyboard.press(key));
    step(name, latencies.at(-1)!);
    await settle(page);
  };
  await page.keyboard.press('Escape');
  await look(page, 'working', target);
  const beforeUndo = await onScreen(page);
  for (let i = 0; i < REPEATS; i++) {
    await pressed('undo', 'ControlOrMeta+z');
    await pressed('redo', 'ControlOrMeta+Shift+z');
  }
  problems.push(
    ...differences('undo and redo', beforeUndo, await onScreen(page))
  );

  // The box was dragged away from the card.
  await look(page, 'working', card);
  const typing: Samples = { frames: [], latencies: [] };
  for (let i = 0; i < 3; i++) {
    const point = await middleOf(page, card);
    const opening = await record(page, () =>
      page.mouse.dblclick(point.x, point.y)
    );
    step('open text editing', opening.latencies.at(-1)!);
    await page.waitForSelector('[contenteditable="true"]');
    await page.keyboard.press('ControlOrMeta+ArrowUp');
    const typed = await record(page, () =>
      page.keyboard.type(TYPED, { delay: 40 })
    );
    typing.frames.push(...typed.frames);
    typing.latencies.push(...typed.latencies);
    await pressed('finish text editing', 'Escape');
  }
  gestures['type in a Markdown card'] = typing;

  const savingAt = performance.now();
  if (!(await page.evaluate(() => window.canvasScale.save())))
    problems.push('saving did not finish');
  step('save after an edit', performance.now() - savingAt);

  const edited = await onScreen(page);
  const cardId = await page.evaluate((i) => window.canvasScale.nodeId(i), card);
  const written = edited.items[cardId]?.split(TYPED.trim()).length ?? 0;
  if (written !== 4)
    problems.push(`the card holds the typed text ${written - 1} times, not 3`);
  problems.push(...differences('server', edited, await onServer(page)));
  for (const source of ['browser', 'server'] as const) {
    await page.evaluate((from) => window.canvasScale.reopen(from), source);
    step(`open again, from the ${source}`, await waitOpened(page));
    problems.push(
      ...differences(`opened from the ${source}`, edited, await onScreen(page))
    );
  }
  return { gestures, steps, problems };
}

const quantile = (values: readonly number[], q: number) => {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * q))]!;
};
const round = (value: number) => Math.round(value * 10) / 10;

function summarize(runs: readonly Run[]) {
  const gestures = Object.keys(runs[0]!.gestures).map((name) => {
    const frames = runs.flatMap((run) => run.gestures[name]!.frames);
    const latencies = runs.flatMap((run) => run.gestures[name]!.latencies);
    const total = frames.reduce((sum, ms) => sum + ms, 0);
    return {
      gesture: name,
      fps: round((frames.length * 1000) / total),
      frameP95: round(quantile(frames, 0.95)),
      frameMax: round(Math.max(...frames)),
      latencyP50: latencies.length ? round(quantile(latencies, 0.5)) : null,
      latencyP95: latencies.length ? round(quantile(latencies, 0.95)) : null,
    };
  });
  const steps = Object.keys(runs[0]!.steps).map((name) => {
    const values = runs.flatMap((run) => run.steps[name]!);
    return {
      step: name,
      samples: values.length,
      median: round(quantile(values, 0.5)),
      p95: round(quantile(values, 0.95)),
      max: round(Math.max(...values)),
    };
  });
  return { gestures, steps };
}

const site = await serve(options.dist);
const profile = mkdtempSync(join(tmpdir(), 'canvas-scale-'));
const context = await chromium.launchPersistentContext(profile, {
  executablePath: options.chrome,
  headless: !options.headed,
  viewport: VIEWPORT,
  deviceScaleFactor: platform() === 'darwin' ? 2 : 1,
  // A window behind another one would otherwise stop drawing.
  args: [
    '--disable-background-timer-throttling',
    '--disable-backgrounding-occluded-windows',
    '--disable-renderer-backgrounding',
  ],
});
const runs: Run[] = [];
const loadBefore = loadavg();
let counts: unknown;
let gpu: string | undefined;
try {
  // Nothing but the page itself: no service, no analytics.
  await context.route(
    (url) => url.protocol.startsWith('http') && url.origin !== site.origin,
    (route) => route.abort()
  );
  await context.addInitScript(installProbe);
  for (let run = 0; run < Number(options.runs); run++) {
    const page = await context.newPage();
    const failures: string[] = [];
    page.on('pageerror', (error) => failures.push(String(error)));
    const cdp = await context.newCDPSession(page);
    await page.goto(`${site.origin}/?nodes=${options.nodes}`);
    const result = await measure(page, cdp);
    counts = await page.evaluate(() => window.canvasScale.counts);
    gpu = await page.evaluate(() => {
      const gl = document.createElement('canvas').getContext('webgl');
      const info = gl?.getExtension('WEBGL_debug_renderer_info');
      return info && gl
        ? String(gl.getParameter(info.UNMASKED_RENDERER_WEBGL))
        : 'none';
    });
    result.problems.push(...failures);
    runs.push(result);
    console.error(`run ${run + 1}: ${result.problems.join('; ') || 'ok'}`);
    if (options.screenshots && run === 0) {
      await look(page, 'overview');
      await page.screenshot({ path: `${options.screenshots}-overview.png` });
      await look(page, 'working', 1526);
      await page.screenshot({ path: `${options.screenshots}-working.png` });
    }
    await page.close();
  }
} finally {
  const summary = runs.length ? summarize(runs) : undefined;
  const report = {
    label: options.label,
    machine: {
      cpu: cpus()[0]?.model,
      cores: cpus().length,
      memoryGb: Math.round(totalmem() / 2 ** 30),
      os: `${platform()} ${release()}`,
      browser: context.browser()?.version(),
      gpu,
      headed: options.headed,
      loadBefore,
      loadAfter: loadavg(),
    },
    scene: counts,
    viewport: VIEWPORT,
    ...summary,
    problems: runs.flatMap((run) => run.problems),
    runs,
  };
  if (summary) {
    console.log(report.machine);
    console.table(summary.gestures);
    console.table(summary.steps);
  }
  if (options.out) writeFileSync(options.out, JSON.stringify(report));
  await context.close();
  site.close();
  rmSync(profile, { recursive: true, force: true });
}
if (runs.some((run) => run.problems.length)) process.exitCode = 1;
