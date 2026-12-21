import { fetchWithToken } from '@core/util/fetchWithToken';
import { cleanup, fireEvent, render, screen, waitFor } from '@solidjs/testing-library';
import { QueryClient, QueryClientProvider } from '@tanstack/solid-query';
import { ok } from 'neverthrow';
import type { ComponentProps } from 'solid-js';
import { afterEach, expect, it, vi } from 'vitest';
import { ImportedArchiveDetail, ImportedArchives } from './imported-archives';

vi.mock('@app/lib/i18n', () => ({
  formatLocale: () => 'en-US',
  interfaceLanguage: () => 'en',
  t: (key: string) => key,
}));
vi.mock('@core/constant/servers', () => ({
  SERVER_HOSTS: { 'agent-harness': 'https://harness.example.com' },
}));
vi.mock('@core/context/user', () => ({ useUserId: () => () => 'owner' }));
vi.mock('@core/util/fetchWithToken', () => ({ fetchWithToken: vi.fn() }));
vi.mock('@ui', () => ({
  Button: (props: ComponentProps<'button'>) => (
    <button type="button" onClick={props.onClick} disabled={props.disabled}>
      {props.children}
    </button>
  ),
}));

const archiveId = '12345678-1234-4234-a234-123456789012';
const sessionId = '42345678-1234-4234-a234-123456789012';
const timestamp = '2026-12-11T08:17:06Z';
const summary = {
  id: archiveId,
  title: 'Imported handoff',
  source: 'claude-code',
  createdAt: timestamp,
  updatedAt: timestamp,
  archivedAt: timestamp,
};
const html = '<img src=x onerror="bad()">\n<script>bad()</script>';

const queryClient = () => new QueryClient({ defaultOptions: { queries: { gcTime: 0 } } });

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

it('shows the source in workspace search and opens an archive identity', async () => {
  vi.mocked(fetchWithToken).mockResolvedValueOnce(ok({ items: [summary], nextCursor: null }));
  const open = vi.fn();
  render(() => (
    <QueryClientProvider client={queryClient()}>
      <ImportedArchives view="live" search="handoff" onOpen={open} />
    </QueryClientProvider>
  ));
  const row = await screen.findByRole('button', { name: /imported handoff.*archived.*claude code/i });
  fireEvent.click(row);
  expect(open).toHaveBeenCalledExactlyOnceWith(archiveId);
});

it('keeps imported markup as text and writes only on an explicit continuation', async () => {
  vi.mocked(fetchWithToken)
    .mockResolvedValueOnce(ok({ ...summary, messages: [{ role: 'assistant', content: html, createdAt: timestamp }] }))
    .mockResolvedValueOnce(ok({ archiveId, sessionId }));
  const continued = vi.fn();
  const { container } = render(() => (
    <QueryClientProvider client={queryClient()}>
      <ImportedArchiveDetail id={archiveId} onBack={vi.fn()} onContinue={continued} />
    </QueryClientProvider>
  ));
  const action = await screen.findByRole('button', { name: 'Continue in Rox' });
  const transcript = screen.getByRole('list', { name: 'Archived messages' });
  expect(screen.getByText('Claude Code · Archive · read only')).toBeTruthy();
  expect(transcript.textContent).toContain(html);
  expect(transcript.querySelector('img, script')).toBeNull();
  expect(transcript.querySelector('time')?.getAttribute('datetime')).toBe(timestamp);
  expect(container.querySelector('textarea, [contenteditable]')).toBeNull();
  expect(fetchWithToken).toHaveBeenCalledExactlyOnceWith(
    `https://harness.example.com/agent-sessions/archives/${archiveId}`,
    expect.objectContaining({ method: 'GET', personalSession: true })
  );
  fireEvent.click(action);
  fireEvent.click(action);
  await waitFor(() => expect(continued).toHaveBeenCalledExactlyOnceWith(sessionId));
  expect(vi.mocked(fetchWithToken).mock.calls.filter(([, request]) => request?.method === 'POST')).toHaveLength(1);
});
