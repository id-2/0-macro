/** @vitest-environment jsdom */
import { cleanup, fireEvent, render, screen, waitFor } from '@solidjs/testing-library';
import { createSignal } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Directory } from './Directory';
import { OwnerAdminProvider, OwnerAdminRoot, useOwnerAdmin } from './OwnerAdmin';
import { Services } from './Services';
import { Usage } from './Usage';
import type { OwnerAdminClient } from './client';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

type Deferred<T> = {
  promise: Promise<T>;
  resolve: (value: T) => void;
  reject: (error: unknown) => void;
};

function deferred<T>(): Deferred<T> {
  const { promise, resolve, reject } = Promise.withResolvers<T>();
  return { promise, resolve, reject };
}

const ACCOUNTS_PAGE = {
  items: [
    {
      account_id: 'acc-alice',
      display_name: 'Алиса',
      handle: 'alice',
      status: 'active',
      company_status: 'linked',
      teams: ['team-1'],
      passkeys: 1,
      assignments: [],
    },
    {
      account_id: 'acc-boris',
      display_name: 'Борис',
      handle: 'boris',
      status: 'active',
      company_status: 'none',
      teams: [],
      passkeys: 0,
      assignments: [],
    },
  ],
  next_offset: null,
};

function mockClient(overrides: Partial<OwnerAdminClient> = {}): OwnerAdminClient {
  return {
    fetchSession: async () => ({ owner_account_id: 'owner-1', csrf_token: 'csrf-1' }),
    readDomain: async () => ({ items: [], next_offset: null }),
    fetchAudit: async () => ({ events: [], next_before: null }),
    previewCommand: async () => {
      throw new Error('preview not stubbed');
    },
    executeCommand: async () => {
      throw new Error('execute not stubbed');
    },
    downloadExport: async () => ({}),
    ...overrides,
  };
}

describe('owner admission gate', () => {
  it('closes the section when the server denies admission', async () => {
    const client = mockClient({
      fetchSession: async () => {
        const error = new Error('Доступ владельца не подтверждён') as Error & {
          status: number;
          code: string;
        };
        error.status = 403;
        error.code = 'forbidden';
        throw error;
      },
    });
    render(() => (
      <OwnerAdminProvider client={client} initialSection="people">
        <OwnerAdminRoot />
      </OwnerAdminProvider>
    ));
    await waitFor(() => {
      expect(screen.getByText(/Раздел владельца закрыт/)).toBeTruthy();
    });
    expect(screen.queryByText('Алиса')).toBeNull();
  });
});

describe('people navigation', () => {
  function renderPeople(client: OwnerAdminClient) {
    return render(() => (
      <OwnerAdminProvider client={client} initialSection="people">
        <Directory search="" initialTab="people" />
      </OwnerAdminProvider>
    ));
  }

  it('opens a person card and returns to the list (keyboard and narrow back)', async () => {
    const client = mockClient({
      readDomain: async () => ACCOUNTS_PAGE,
    });
    renderPeople(client);
    await waitFor(() => {
      expect(screen.getByText('Алиса')).toBeTruthy();
    });

    const list = screen.getByRole('listbox');
    fireEvent.keyDown(list, { key: 'ArrowDown' });
    await waitFor(() => {
      expect(screen.getByText('Назначения тарифа')).toBeTruthy();
    });

    // Narrow-screen back control returns to the previously focused row.
    fireEvent.click(screen.getByText('← К списку'));
    await waitFor(() => {
      expect(screen.queryByText('Назначения тарифа')).toBeNull();
      expect(screen.getByText('Алиса')).toBeTruthy();
    });

    // Escape also clears the selected card.
    fireEvent.click(screen.getByText('Алиса'));
    await waitFor(() => {
      expect(screen.getByText('Назначения тарифа')).toBeTruthy();
    });
    fireEvent.keyDown(screen.getByRole('listbox'), { key: 'Escape' });
    await waitFor(() => {
      expect(screen.queryByText('Назначения тарифа')).toBeNull();
    });
  });

  it('drops a late response from the previous search', async () => {
    const first = deferred<unknown>();
    const second = deferred<unknown>();
    const calls: string[] = [];
    const client = mockClient({
      readDomain: async (_ctx, _csrf, _domain, query) => {
        const search = (query as { search?: string }).search ?? '';
        calls.push(search);
        if (calls.length === 1) return first.promise;
        return second.promise;
      },
    });
    const [search, setSearch] = createSignal('');
    render(() => (
      <OwnerAdminProvider client={client} initialSection="people">
        <Directory search={search()} initialTab="people" />
      </OwnerAdminProvider>
    ));
    await waitFor(() => {
      expect(calls.length).toBeGreaterThanOrEqual(1);
    });
    setSearch('alice');
    await waitFor(() => {
      expect(calls).toContain('alice');
    });
    // The first search resolves late, after the switch: it must not paint.
    first.resolve({
      items: [
        {
          account_id: 'acc-stale',
          display_name: 'Протухший',
          status: 'active',
        },
      ],
      next_offset: null,
    });
    second.resolve(ACCOUNTS_PAGE);
    await waitFor(() => {
      expect(screen.getByText('Алиса')).toBeTruthy();
    });
    expect(screen.queryByText('Протухший')).toBeNull();
  });

  it('clears all owner data when the session closes', async () => {
    let close!: () => void;
    function CloseProbe() {
      const owner = useOwnerAdmin();
      close = () => owner.closeSession();
      return <></>;
    }
    const client = mockClient({
      readDomain: async () => ACCOUNTS_PAGE,
    });
    render(() => (
      <OwnerAdminProvider client={client} initialSection="people">
        <CloseProbe />
        <Directory search="" initialTab="people" />
      </OwnerAdminProvider>
    ));
    await waitFor(() => {
      expect(screen.getByText('Алиса')).toBeTruthy();
    });
    close();
    await waitFor(() => {
      // Loading state returns and no previous owner data remains visible.
      expect(screen.queryByText('Алиса')).toBeNull();
    });
  });
});

describe('source gaps', () => {
  it('renders an unknown error count as unknown, never as zero', async () => {
    const client = mockClient({
      readDomain: async () => ({
        rows: [
          {
            service: 'gateway',
            observed: { state: 'unknown', detail: 'нет фактов' },
            coverage: { state: 'unknown', detail: 'нет покрытия' },
            errors_24h: null,
            latency_ms: null,
            queue: { state: 'unknown', pending: 0, reason: 'нет данных' },
            affected_people: null,
            applicable_limits: [],
            supported_commands: [],
          },
        ],
        gaps: ['gateway: факты отсутствуют'],
        window_hours: 24,
        generated_at: '2026-12-15T00:00:00Z',
      }),
    });
    render(() => (
      <OwnerAdminProvider client={client} initialSection="services">
        <Services search="" />
      </OwnerAdminProvider>
    ));
    await waitFor(() => {
      expect(screen.getByText('gateway')).toBeTruthy();
    });
    fireEvent.click(screen.getByText('gateway'));
    await waitFor(() => {
      expect(screen.getByText(/Пробелы источника/)).toBeTruthy();
    });
    // Unknown markers are present; a bare zero must not stand in for them.
    const unknowns = document.querySelectorAll('.owner-unknown');
    expect(unknowns.length).toBeGreaterThan(0);
  });
});

describe('bots’ spend', () => {
  it('stands apart from the ledger’s total and says what has no price', async () => {
    const client = mockClient({
      readDomain: async () => ({
        items: [{ usage_id: 1, model: 'chat-model', cost_usd: 2 }],
        next_offset: null,
      }),
    });
    const asked: { from: string; until: string }[] = [];
    render(() => (
      <OwnerAdminProvider client={client} initialSection="spend">
        <Usage
          search=""
          loadBots={async (_ctx, window) => {
            asked.push(window);
            return { usd: 7.25, calls: 40, unpriced: 3 };
          }}
        />
      </OwnerAdminProvider>
    ));

    const bots = (await screen.findByText('7.2500')).closest('dd');
    expect(bots?.textContent).toContain('без цены: 3');
    const total = await screen.findByText('Стоимость, USD');
    expect(total.nextElementSibling?.textContent).toBe('2.0000');

    // The console opens on seven days.
    const [window] = asked;
    if (!window) throw new Error('The bots’ spend was not read');
    expect(Date.parse(window.until) - Date.parse(window.from)).toBe(
      7 * 24 * 3_600_000
    );
  });
});

beforeEach(() => {
  vi.stubGlobal(
    'matchMedia',
    vi.fn(() => ({
      matches: false,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    }))
  );
});
