import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig } from '@playwright/test';

const PORT = process.env.KB_TEST_PORT ?? '3539';
const EVIDENCE_DIR =
  process.env.KB_EVIDENCE_DIR ?? path.join(os.tmpdir(), 'kb-phase1-evidence');

export default defineConfig({
  testDir: fileURLToPath(new URL('.', import.meta.url)),
  testMatch: '*.browser.e2e.ts',
  workers: 1,
  timeout: 120_000,
  outputDir: path.join(EVIDENCE_DIR, 'playwright-output'),
  use: {
    baseURL: `http://localhost:${PORT}`,
    video: 'on',
    launchOptions: {
      executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
    },
  },
  webServer: {
    command: `ROX_DEV_HTTPS=false bunx vite --port ${PORT} --strictPort`,
    cwd: fileURLToPath(new URL('../../', import.meta.url)),
    url: `http://localhost:${PORT}/app/`,
    reuseExistingServer: false,
    timeout: 60_000,
  },
});
