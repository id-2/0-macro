import { fetchWithToken } from '@core/util/fetchWithToken';
import { queryClient } from '@queries/client';
import { render, waitFor } from '@solidjs/testing-library';
import { QueryClientProvider } from '@tanstack/solid-query';
import { ok } from 'neverthrow';
import { afterEach, expect, it, vi } from 'vitest';
import type { DryRun } from '../core/dry-run';
import { useDryRunQuery } from './dry-run';

vi.mock('@core/util/fetchWithToken', () => ({ fetchWithToken: vi.fn() }));

afterEach(() => {
  queryClient.clear();
});

it('reads what a trial drafted, with what to say of it', async () => {
  const about = { special: 'open_page', subject: 'News' };
  const draft = { action_type: 'read', recipients: ['web:a.example'] };
  vi.mocked(fetchWithToken).mockResolvedValue(
    ok({
      run_id: 'r1',
      status: 'completed',
      by_person: true,
      current: true,
      drafts: [
        { ...draft, summary: 'Открыть веб-страницу', details: about },
        // From a server that doesn't send them yet.
        { ...draft, summary: 'Open a web page' },
      ],
    })
  );
  let run: () => DryRun | undefined = () => undefined;
  function Reader() {
    run = useDryRunQuery(
      () => 'routine-1',
      () => true
    );
    return null;
  }
  render(() => (
    <QueryClientProvider client={queryClient}>
      <Reader />
    </QueryClientProvider>
  ));

  await waitFor(() => expect(run()?.state).toBe('finished'));
  expect(run()?.drafts.map((one) => one.about)).toEqual([about, undefined]);
});
