import { defineConfig } from '@playwright/test';
import { reportFile, sessionFile, siteOrigin } from './site';

// The browser half of the release check: it opens a deployed site as a
// signed-in person. README.md says how to run it and hand its report on.
export default defineConfig({
  testDir: '.',
  testMatch: '*.spec.ts',
  // Read by `rox_automation.site_check`, which refuses another site's report.
  metadata: { siteCheckOrigin: siteOrigin() },
  timeout: 90_000,
  expect: { timeout: 30_000 },
  // One person's session, and one document at a time.
  workers: 1,
  // A second attempt separates a slow start from a broken release; the report
  // still names it as flaky.
  retries: 1,
  reporter: [['list'], ['json', { outputFile: reportFile() }]],
  use: {
    baseURL: siteOrigin(),
    storageState: sessionFile(),
    actionTimeout: 30_000,
    viewport: { width: 1440, height: 900 },
    // Traces and screenshots of a real account hold its session and content.
    trace: 'off',
    screenshot: 'off',
    video: 'off',
    ignoreHTTPSErrors: ['localhost', '127.0.0.1'].includes(
      new URL(siteOrigin()).hostname
    ),
    launchOptions: {
      executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
    },
  },
});
