import { cleanup, render, screen } from '@solidjs/testing-library';
import { afterEach, expect, it, vi } from 'vitest';
import type { ChatExportJob } from '../agent-setup';
import { AgentSetupArchive } from './AgentSetupArchive';

const { latestExport, exportProgress } = vi.hoisted(() => ({
  latestExport: vi.fn(),
  exportProgress: vi.fn(),
}));
vi.mock('../agent-setup-api', () => ({
  agentSetupApi: { latestExport, exportProgress },
}));
vi.mock('../agent-setup-copy', () => ({
  setupCopy: () => ({
    uploadQueued: 'Queued',
    uploadProcessing: 'Processing',
    uploadFailed: 'Import failed',
    processed: 'Processed',
  }),
}));
vi.mock('@ui', () => ({ Button: () => null }));

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

it('renders unknown totals without a value and displays counts once available', async () => {
  vi.useFakeTimers();
  const queued: ChatExportJob = {
    jobId: 'export',
    status: 'queued',
    processed: 0,
    total: null,
    imported: 0,
    duplicates: 0,
    error: null,
  };
  latestExport.mockResolvedValue({ job: queued });
  exportProgress.mockResolvedValueOnce({
    ...queued,
    status: 'processing',
    processed: 1,
    imported: 1,
    total: 3,
  });
  exportProgress.mockResolvedValueOnce({
    ...queued,
    status: 'failed',
    error: { code: 'invalid_export', message: 'Invalid export' },
  });
  render(() => <AgentSetupArchive runId="run" writable={false} />);

  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByRole('progressbar').hasAttribute('value')).toBe(false);

  await vi.advanceTimersByTimeAsync(2_000);
  const progress = screen.getByRole<HTMLProgressElement>('progressbar');
  expect(progress.value).toBe(1);
  expect(progress.max).toBe(3);

  await vi.advanceTimersByTimeAsync(2_000);
  expect(screen.queryByRole('progressbar')).toBeNull();
  expect(screen.getByRole('status').textContent).toContain('Import failed');
});
