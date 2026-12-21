import path from 'node:path';
import { defineConfig, devices } from '@playwright/test';

/**
 * Playwright configuration for Rox Stage 1 (Flags + Passwords) and Stages II-IV
 * (Extensions Platform, Curated 50-Package Marketplace, Chains, UI/a11y, Perf).
 *
 * Targets the isolated local stack (`just run_local --no-doppler --instance rox-plugins`).
 * Runs serially (1 worker) with Russian UI as default (`ru-RU`) and
 * `ignoreHTTPSErrors: true` for the local self-signed development CA.
 */
const isLocalE2E = process.env.LOCAL_E2E !== 'false';
const proxyOrigin =
  process.env.LOCAL_E2E_BASE_URL ??
  process.env.ROX_PROXY_ORIGIN ??
  'https://localhost:20443/app';
const evidenceDir =
  process.env.ROX_EVIDENCE_DIR ??
  path.resolve(process.cwd(), 'test-results/rox-ext-evidence');

export default defineConfig({
  testDir: '.',
  testMatch: '*.spec.ts',
  fullyParallel: false,
  workers: 1,
  forbidOnly: !!process.env.CI,
  retries: 0,
  timeout: 120_000,
  expect: {
    timeout: 20_000,
  },
  outputDir: path.join(evidenceDir, 'playwright-output'),
  reporter: process.env.CI
    ? [
        ['list', { printSteps: true }],
        ['json', { outputFile: path.join(evidenceDir, 'report.json') }],
        [
          'html',
          {
            outputFolder: path.join(evidenceDir, 'html-report'),
            open: 'never',
          },
        ],
      ]
    : [
        ['list', { printSteps: true }],
        ['json', { outputFile: path.join(evidenceDir, 'report.json') }],
      ],
  use: {
    baseURL: proxyOrigin,
    ignoreHTTPSErrors: isLocalE2E,
    locale: 'ru-RU',
    timezoneId: 'Europe/Moscow',
    extraHTTPHeaders: {
      'Accept-Language': 'ru-RU,ru;q=0.9,en;q=0.5',
    },
    viewport: { width: 1440, height: 900 },
    trace: process.env.ROX_TRACE_ALWAYS === 'true' ? 'on' : 'retain-on-failure',
    screenshot: 'only-on-failure',
    video: 'off',
    actionTimeout: 20_000,
    navigationTimeout: 45_000,
  },
  projects: [
    {
      name: 'rox-ext-desktop-ru',
      use: {
        ...devices['Desktop Chrome'],
        locale: 'ru-RU',
        viewport: { width: 1440, height: 900 },
        ignoreHTTPSErrors: isLocalE2E,
        launchOptions: {
          executablePath:
            process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH || undefined,
          args: [
            '--js-flags=--expose-gc',
            '--disable-background-timer-throttling',
          ],
        },
      },
    },
    {
      name: 'rox-ext-narrow-ru',
      testMatch: /(stage1-passwords|chains-and-ui)\.spec\.ts/,
      use: {
        ...devices['Desktop Chrome'],
        locale: 'ru-RU',
        // Narrow browser viewport (explicitly distinct from native mobile shell).
        viewport: { width: 390, height: 844 },
        isMobile: false,
        ignoreHTTPSErrors: isLocalE2E,
        launchOptions: {
          executablePath:
            process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH || undefined,
        },
      },
    },
  ],
});
