/**
 * Performance & Resource Leak Benchmark Suite (BASE vs NEW-0 vs NEW-5 vs NEW-ALL).
 *
 * Implements `proposals/A24/perf-plan.md` (M1, M1b, M2, M3, M4, M5, M6, M7, M8).
 * Never invents numbers: records raw samples, browser version, HEAD SHA, and
 * timestamps under `evidence/A24/perf/<HEAD-sha>/`.
 *
 * Usage:
 *   LOCAL_E2E=true ROX_PERF_CONFIG=NEW-5 ROX_HEAD_SHA=$(git rev-parse HEAD) \
 *     bunx playwright test --config apps/web/tests/rox-ext/playwright.config.ts perf-benchmark.spec.ts
 */
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { type CDPSession, expect, type Page, test } from '@playwright/test';
import {
  CATALOG_ALL,
  ExtensionsApiClient,
  loadStackEnv,
  openPersonaSession,
  percentile,
  personaDssBaseUrl,
  writeEvidence,
} from './helpers/rox-ext-harness';

type PerfConfig = 'BASE' | 'NEW-0' | 'NEW-5' | 'NEW-ALL';

const NEW_5_PACKAGES = [
  'rox.team-tasks',
  'rox.interactive-answers',
  'rox.agent-graph',
  'rox.work-progress',
  'rox.connections.manager',
] as const;

const env = loadStackEnv();
const perfConfig = (process.env.ROX_PERF_CONFIG ?? 'NEW-0') as PerfConfig;
const sampleCount = Number(process.env.ROX_PERF_SAMPLES ?? '30');
const apiRequestCount = Number(process.env.ROX_PERF_API_SAMPLES ?? '200');
const enableDisableCycles = Number(process.env.ROX_PERF_CYCLES ?? '20');

async function measureHeapAfterGc(cdp: CDPSession): Promise<number> {
  await cdp.send('HeapProfiler.enable');
  await cdp.send('HeapProfiler.collectGarbage');
  const metrics = (await cdp.send('Performance.getMetrics')) as {
    metrics: Array<{ name: string; value: number }>;
  };
  const heap = metrics.metrics.find((m) => m.name === 'JSHeapUsedSize');
  return heap?.value ?? 0;
}

async function countWindowAndDocumentListeners(
  cdp: CDPSession
): Promise<{ windowListeners: number; documentListeners: number }> {
  const winEval = (await cdp.send('Runtime.evaluate', {
    expression: 'window',
    returnByValue: false,
  })) as { result: { objectId?: string } };
  const docEval = (await cdp.send('Runtime.evaluate', {
    expression: 'document',
    returnByValue: false,
  })) as { result: { objectId?: string } };

  const winRes = winEval.result.objectId
    ? ((await cdp.send('DOMDebugger.getEventListeners', {
        objectId: winEval.result.objectId,
      })) as { listeners: unknown[] })
    : { listeners: [] };
  const docRes = docEval.result.objectId
    ? ((await cdp.send('DOMDebugger.getEventListeners', {
        objectId: docEval.result.objectId,
      })) as { listeners: unknown[] })
    : { listeners: [] };

  return {
    windowListeners: winRes.listeners.length,
    documentListeners: docRes.listeners.length,
  };
}

async function measureColdInitialLoad(page: Page, cdp: CDPSession) {
  await cdp.send('Network.enable');
  await cdp.send('Network.setCacheDisabled', { cacheDisabled: true });

  await page.goto('/app/', { waitUntil: 'load' });
  // A live stack never reaches network idle; give late dynamic imports time.
  await page.waitForTimeout(5000);

  return page.evaluate(() => {
    const entries = performance.getEntriesByType(
      'resource'
    ) as PerformanceResourceTiming[];
    const relevant = entries.filter(
      (e) =>
        ['script', 'link', 'css', 'fetch', 'other'].includes(e.initiatorType) ||
        /\.(js|mjs|css|wasm|woff2?)(\?|$)/i.test(e.name)
    );
    let transferBytes = 0;
    let decodedBytes = 0;
    const scriptUrls: string[] = [];
    for (const r of relevant) {
      transferBytes += r.transferSize;
      decodedBytes += r.decodedBodySize;
      if (/\.m?js(\?|$)/i.test(r.name)) {
        scriptUrls.push(r.name);
      }
    }
    return {
      transferBytes,
      decodedBytes,
      requestCount: relevant.length,
      scriptUrls,
    };
  });
}

test.describe
  .serial(`Performance Benchmark — ${perfConfig}`, () => {
    test.skip(
      !env.localE2E,
      'Requires isolated local stack (`LOCAL_E2E=true` with `--static-frontend`).'
    );

    test('M1 & M1b: initial bundle transfer/decoded size & static startup chunks', async ({
      browser,
    }) => {
      const ada = await openPersonaSession(browser, env, 'ada', {
        blockExternal: true,
      });
      try {
        const cdp = await ada.context.newCDPSession(ada.page);
        // Discard 1 warm-up run per A24/perf-plan.md §1.
        await measureColdInitialLoad(ada.page, cdp);

        const m1 = await measureColdInitialLoad(ada.page, cdp);
        expect(m1.requestCount).toBeGreaterThan(0);

        writeEvidence(env, `A24/perf/${env.headSha}/m1-${perfConfig}.json`, {
          headSha: env.headSha,
          config: perfConfig,
          browserVersion: browser.version(),
          recordedAt: new Date().toISOString(),
          ...m1,
        });

        // M1b: Measure static startup chunks in apps/web/dist if present.
        const distDir =
          process.env.ROX_WEB_DIST_DIR ??
          path.resolve(process.cwd(), 'dist/assets');
        if (fs.existsSync(distDir)) {
          const files = fs
            .readdirSync(distDir)
            .filter((f) => /\.(js|css|wasm)$/.test(f));
          let rawBytes = 0;
          let gzipBytes = 0;
          let brotliBytes = 0;
          for (const file of files) {
            const buf = fs.readFileSync(path.join(distDir, file));
            rawBytes += buf.byteLength;
            gzipBytes += zlib.gzipSync(buf).byteLength;
            brotliBytes += zlib.brotliCompressSync(buf).byteLength;
          }
          writeEvidence(env, `A24/perf/${env.headSha}/m1b-${perfConfig}.json`, {
            headSha: env.headSha,
            config: perfConfig,
            fileCount: files.length,
            rawBytes,
            gzipBytes,
            brotliBytes,
          });
        }
      } finally {
        await ada.context.close();
      }
    });

    test('M2 & M3: catalog open & first action latency (p50/p95 over 30 runs)', async ({
      browser,
    }) => {
      test.setTimeout(600_000);
      test.skip(
        perfConfig === 'BASE',
        'BASE build has no extensions catalog (M2/M3 are n/a for BASE).'
      );

      const ada = await openPersonaSession(browser, env, 'ada', {
        blockExternal: true,
      });
      try {
        const m2Samples: number[] = [];
        const m3Samples: number[] = [];

        // Warm-up run (discarded).
        await ada.page.goto('/app/extensions/browse', {
          waitUntil: 'domcontentloaded',
        });
        await expect(ada.page.getByTestId('catalog-results')).toBeVisible({
          timeout: 45_000,
        });

        for (let i = 0; i < sampleCount; i += 1) {
          await ada.page.goto('/app/', { waitUntil: 'domcontentloaded' });
          const start = performance.now();
          await ada.page.goto('/app/extensions/browse', {
            waitUntil: 'domcontentloaded',
          });
          await expect(
            ada.page.getByTestId('extension-tile').first()
          ).toBeVisible({ timeout: 45_000 });
          const markDuration = await ada.page.evaluate(() => {
            const openMark = performance
              .getEntriesByName('rox-ext:catalog-open')
              .at(-1);
            const readyMark = performance
              .getEntriesByName('rox-ext:catalog-ready')
              .at(-1);
            if (
              openMark &&
              readyMark &&
              readyMark.startTime >= openMark.startTime
            ) {
              return readyMark.startTime - openMark.startTime;
            }
            return null;
          });
          m2Samples.push(markDuration ?? performance.now() - start);
        }

        if (perfConfig === 'NEW-5' || perfConfig === 'NEW-ALL') {
          for (let i = 0; i < sampleCount; i += 1) {
            await ada.page.goto('/app/extensions/browse', {
              waitUntil: 'domcontentloaded',
            });
            const tile = ada.page
              .getByTestId('extension-tile')
              .filter({ hasText: 'Граф агентов' })
              .first();
            await expect(tile).toBeVisible({ timeout: 45_000 });
            const start = performance.now();
            await tile.getByRole('link').click();
            await expect(
              ada.page.getByRole('heading', { level: 1, name: 'Граф агентов' })
            ).toBeVisible({ timeout: 45_000 });
            m3Samples.push(performance.now() - start);
          }
        }

        writeEvidence(env, `A24/perf/${env.headSha}/m2-${perfConfig}.json`, {
          headSha: env.headSha,
          config: perfConfig,
          n: m2Samples.length,
          p50Ms: percentile(m2Samples, 50),
          p95Ms: percentile(m2Samples, 95),
          minMs: Math.min(...m2Samples),
          maxMs: Math.max(...m2Samples),
          samples: m2Samples,
        });

        if (m3Samples.length > 0) {
          writeEvidence(env, `A24/perf/${env.headSha}/m3-${perfConfig}.json`, {
            headSha: env.headSha,
            config: perfConfig,
            n: m3Samples.length,
            p50Ms: percentile(m3Samples, 50),
            p95Ms: percentile(m3Samples, 95),
            minMs: Math.min(...m3Samples),
            maxMs: Math.max(...m3Samples),
            samples: m3Samples,
          });
        }
      } finally {
        await ada.context.close();
      }
    });

    test('M4, M5, M6, M7: idle heap, 20 enable/disable cycles listener/heap leak check & disabled startup inertness', async ({
      browser,
    }) => {
      test.setTimeout(600_000);
      const ada = await openPersonaSession(browser, env, 'ada', {
        blockExternal: true,
      });
      try {
        const cdp = await ada.context.newCDPSession(ada.page);
        await cdp.send('Performance.enable');

        // M4: 5 idle heap samples after forced GC.
        const idleHeapSamples: number[] = [];
        for (let i = 0; i < 5; i += 1) {
          await ada.page.goto('/app/', { waitUntil: 'load' });
          await ada.page.waitForTimeout(500);
          idleHeapSamples.push(await measureHeapAfterGc(cdp));
        }
        const medianIdleHeap = percentile(idleHeapSamples, 50);
        const idleSpread =
          Math.max(...idleHeapSamples) - Math.min(...idleHeapSamples);

        writeEvidence(env, `A24/perf/${env.headSha}/m4-${perfConfig}.json`, {
          headSha: env.headSha,
          config: perfConfig,
          medianHeapBytes: medianIdleHeap,
          spreadBytes: idleSpread,
          samples: idleHeapSamples,
        });

        if (perfConfig === 'BASE') {
          return;
        }

        const api = new ExtensionsApiClient(
          ada.context.request,
          personaDssBaseUrl(env.proxyOrigin, 'ada')
        );
        const profiles = await api.profiles();
        const profileId = profiles.find(
          (p) => p.kind === 'personal'
        )!.profileId;

        // Ensure NEW-5 packages are installed.
        const targetPackages =
          perfConfig === 'NEW-ALL'
            ? CATALOG_ALL.map((c) => c.roxId)
            : [...NEW_5_PACKAGES];

        for (const pkgId of targetPackages) {
          const diag = await api.diagnostics(profileId, pkgId);
          if (!diag.find((d) => d.state !== 'removed')) {
            await api.planConsentAndApply(profileId, pkgId, 'install', {
              version: '0.1.0',
            });
          }
        }

        // M5 & M6: 20 enable/disable cycles on NEW-5 packages.
        let cycle1Listeners = { windowListeners: 0, documentListeners: 0 };
        let cycle20Listeners = { windowListeners: 0, documentListeners: 0 };
        let cycle1Heap = 0;
        let cycle20Heap = 0;

        await ada.page.goto('/app/extensions/installed', {
          waitUntil: 'load',
        });
        await ada.page.waitForTimeout(500);

        for (let cycle = 1; cycle <= enableDisableCycles; cycle += 1) {
          for (const pkgId of NEW_5_PACKAGES) {
            await api.planConsentAndApply(profileId, pkgId, 'enable');
          }
          for (const pkgId of NEW_5_PACKAGES) {
            await api.planConsentAndApply(profileId, pkgId, 'disable');
          }

          if (cycle === 1) {
            cycle1Listeners = await countWindowAndDocumentListeners(cdp);
            cycle1Heap = await measureHeapAfterGc(cdp);
          }
          if (cycle === enableDisableCycles) {
            cycle20Listeners = await countWindowAndDocumentListeners(cdp);
            cycle20Heap = await measureHeapAfterGc(cdp);
          }
        }

        writeEvidence(env, `A24/perf/${env.headSha}/m5-${perfConfig}.json`, {
          headSha: env.headSha,
          config: perfConfig,
          cycles: enableDisableCycles,
          cycle1Listeners,
          cycle20Listeners,
        });

        const heapDelta = cycle20Heap - cycle1Heap;
        writeEvidence(env, `A24/perf/${env.headSha}/m6-${perfConfig}.json`, {
          headSha: env.headSha,
          config: perfConfig,
          cycles: enableDisableCycles,
          cycle1HeapBytes: cycle1Heap,
          cycle20HeapBytes: cycle20Heap,
          heapDeltaBytes: heapDelta,
          idleSpreadBytes: idleSpread,
        });

        // M7: Disabled packages are inert at startup — 0 package chunks fetched.
        const m7Load = await measureColdInitialLoad(ada.page, cdp);
        const leakedExtensionChunks = m7Load.scriptUrls.filter(
          (u) => u.includes('/extensions/rox.') || u.includes('rox.team-tasks')
        );
        writeEvidence(env, `A24/perf/${env.headSha}/m7-${perfConfig}.json`, {
          headSha: env.headSha,
          config: perfConfig,
          fetchedScriptCount: m7Load.scriptUrls.length,
          leakedExtensionChunks,
        });

        // P-3: listener counts after 20 enable/disable cycles (100 toggles) must not show
        // per-cycle growth (allow at most <=2 one-off background shell listeners).
        expect(
          Math.abs(
            cycle20Listeners.windowListeners - cycle1Listeners.windowListeners
          ),
          `window listener drift over ${enableDisableCycles} cycles (${cycle1Listeners.windowListeners} -> ${cycle20Listeners.windowListeners})`
        ).toBeLessThanOrEqual(2);
        expect(
          Math.abs(
            cycle20Listeners.documentListeners -
              cycle1Listeners.documentListeners
          ),
          `document listener drift over ${enableDisableCycles} cycles (${cycle1Listeners.documentListeners} -> ${cycle20Listeners.documentListeners})`
        ).toBeLessThanOrEqual(2);

        // Server registrations must all be 0 while disabled.
        for (const pkgId of NEW_5_PACKAGES) {
          const diag = await api.diagnostics(profileId, pkgId);
          expect(diag[0]?.registrations).toEqual({
            agentTools: 0,
            serverEventHandlers: 0,
            backgroundTasks: 0,
            executorAdapters: 0,
          });
        }

        expect(
          leakedExtensionChunks,
          'Disabled extensions must not fetch package chunks at startup'
        ).toEqual([]);
      } finally {
        await ada.context.close();
      }
    });

    test('M8: server-side catalog & package detail API p50/p95 over 200 sequential requests', async ({
      browser,
    }) => {
      test.setTimeout(300_000);
      test.skip(perfConfig === 'BASE', 'BASE build has no /extensions API.');

      const ada = await openPersonaSession(browser, env, 'ada', {
        blockExternal: true,
      });
      try {
        const api = new ExtensionsApiClient(
          ada.context.request,
          personaDssBaseUrl(env.proxyOrigin, 'ada')
        );
        const listSamples: number[] = [];
        const detailSamples: number[] = [];

        for (let i = 0; i < apiRequestCount; i += 1) {
          const t0 = performance.now();
          await api.catalog();
          listSamples.push(performance.now() - t0);

          const t1 = performance.now();
          const detailRes = await api.packageDetail('rox.team-tasks');
          expect(detailRes.status()).toBe(200);
          detailSamples.push(performance.now() - t1);
        }

        writeEvidence(env, `A24/perf/${env.headSha}/m8-${perfConfig}.json`, {
          headSha: env.headSha,
          config: perfConfig,
          n: apiRequestCount,
          catalogList: {
            p50Ms: percentile(listSamples, 50),
            p95Ms: percentile(listSamples, 95),
            maxMs: Math.max(...listSamples),
          },
          packageDetail: {
            p50Ms: percentile(detailSamples, 50),
            p95Ms: percentile(detailSamples, 95),
            maxMs: Math.max(...detailSamples),
          },
        });
      } finally {
        await ada.context.close();
      }
    });
  });
