import { fileURLToPath } from 'node:url';
import { defineConfig } from '@playwright/test';

// Separate from the channel CI ledger and its channel-history global setup.
export default defineConfig({
  testDir: '.',
  outputDir: '.run/document/test-results',
  reporter: [
    ['list'],
    [
      'json',
      {
        outputFile: fileURLToPath(
          new URL('./.run/document/playwright-report.json', import.meta.url)
        ),
      },
    ],
  ],
  workers: 1,
  retries: 0,
  forbidOnly: !!process.env.CI,
  timeout: 90_000,
  expect: { timeout: 15_000 },
  projects: [
    { name: 'document-network', testMatch: 'document-network.e2e.ts' },
    {
      name: 'document-collaboration',
      testMatch: 'document-collaboration.e2e.ts',
    },
  ],
  use: {
    browserName: 'chromium',
    trace: 'off',
    screenshot: 'off',
    video: 'off',
    launchOptions: {
      executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
    },
  },
});
