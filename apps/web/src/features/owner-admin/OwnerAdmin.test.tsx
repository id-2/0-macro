/** @vitest-environment jsdom */
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@solidjs/testing-library';
import { createSignal } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { OwnerAdminClient, OwnerCommand } from './client';
import { Directory } from './Directory';
import { OwnerOverview } from './Overview';
import {
  CommandRunner,
  OwnerAdminProvider,
  OwnerAdminRoot,
  useOwnerAdmin,
} from './OwnerAdmin';
import { Services } from './Services';
import { Usage } from './Usage';

vi.mock('@queries/auth/ai-billing', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  useAiBillingPlansQuery: () => ({
    data: {
      plans: [
        { tier: 'free', included_ai_cents_per_seat: 500 },
        { tier: 'business', included_ai_cents_per_seat: 6000 },
      ],
    },
  }),
}));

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

function mockClient(
  overrides: Partial<OwnerAdminClient> = {}
): OwnerAdminClient {
  return {
    fetchSession: async () => ({
      owner_account_id: 'owner-1',
      csrf_token: 'csrf-1',
    }),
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

describe('server-authorized owner Sudo', () => {
  it.each([
    ['allocations', 'set_allocation', true],
    ['supply', 'upsert_pool', false],
  ] as const)(
    'retains explicit confirmation for %s and requires a fresh key for critical changes',
    async (domain, action, routine) => {
      const sign = vi.fn(async () => undefined);
      const executeCommand = vi.fn<OwnerAdminClient['executeCommand']>(
        async (_ctx, _csrf, payload) => ({
          command_id: payload.command.command_id,
          target_id: 'target',
          generation: 1,
        })
      );
      const command: OwnerCommand = {
        command_id: '',
        reason: 'policy_change',
        action: { kind: 'change', domain, input: { action } },
      };
      const client = mockClient({
        fetchSession: async () => ({
          owner_account_id: 'owner-1',
          csrf_token: 'csrf-1',
          sudo_expires_at: new Date(Date.now() + 60_000).toISOString(),
        }),
        previewCommand: async (_ctx, _csrf, command) => ({
          command,
          preview_id: 'preview',
          version: 1,
          challenge: 'Y2hhbGxlbmdl',
          rp_id: 'localhost',
          expires_at: new Date(Date.now() + 60_000).toISOString(),
          allow_credentials: [],
          user_verification: 'required',
          requires_assertion: false,
          before: {},
          after: {},
        }),
        executeCommand,
      });
      render(() => (
        <OwnerAdminProvider client={client}>
          <CommandRunner
            draft={() => ({
              label: 'Просмотреть команду',
              command,
              supported: true,
            })}
            sign={sign}
          />
        </OwnerAdminProvider>
      ));
      await waitFor(() =>
        expect(
          screen.getByRole('button', { name: 'Просмотреть команду' })
        ).toBeTruthy()
      );
      await Promise.resolve();
      fireEvent.click(
        screen.getByRole('button', { name: 'Просмотреть команду' })
      );
      await waitFor(() => screen.getByText('Предварительный эффект'));
      const apply = screen.getByRole('button', {
        name: routine
          ? 'Применить в режиме подтверждённых правок'
          : 'Применить с ключом',
      });
      expect((apply as HTMLButtonElement).disabled).toBe(true);
      fireEvent.click(screen.getByLabelText(/Подтверждаю именно/));
      fireEvent.click(apply);
      if (routine) {
        await waitFor(() => expect(executeCommand).toHaveBeenCalledOnce());
        expect(executeCommand.mock.calls[0][2]).not.toHaveProperty('assertion');
        expect(sign).not.toHaveBeenCalled();
      } else {
        await waitFor(() => expect(sign).toHaveBeenCalledOnce());
        expect(executeCommand).not.toHaveBeenCalled();
      }
    }
  );
});

describe('owner supply overview', () => {
  it('does not turn an unavailable supply projection into an empty pool list', async () => {
    const readDomain = vi
      .fn<OwnerAdminClient['readDomain']>()
      .mockRejectedValueOnce(
        Object.assign(new Error('Данные шлюза недоступны'), { status: 503 })
      )
      .mockResolvedValue({
        pools: [],
        total_fallback_requests_24h: 0,
        free_fallback_pool_id: 'pool_free_models',
      });
    render(() => (
      <OwnerAdminProvider client={mockClient({ readDomain })}>
        <OwnerOverview />
      </OwnerAdminProvider>
    ));
    await waitFor(() =>
      expect(screen.getByRole('alert').textContent).toContain(
        'Данные шлюза недоступны'
      )
    );
    expect(screen.queryByText(/Пулы не настроены/)).toBeNull();
    fireEvent.click(
      screen.getByRole('button', { name: 'Повторить безопасно' })
    );
    await waitFor(() =>
      expect(screen.getByText(/Пулы не настроены/)).toBeTruthy()
    );
  });
});

describe('owner grouped navigation', () => {
  it('uses the configured route for a linked capacity view and switches to spend and audit', async () => {
    const source = {
      provider: 'openai_api',
      route_provider: 'openai',
      models: ['gpt-test'],
    };
    const readDomain = vi.fn<OwnerAdminClient['readDomain']>(
      async (_ctx, _csrf, domain) => {
        if (domain === 'supply')
          return {
            pools: [
              {
                pool_id: 'test',
                name: 'Тестовый пул',
                enabled: true,
                sources: [source, source],
              },
            ],
          };
        if (domain === 'capacity')
          return {
            pool: { provider: 'openai', models: ['gpt-test'] },
            demand_minutes: 12,
            days_with_facts: 3,
            window_days: 28,
            scenario: true,
            resources: [
              {
                resource: 'rate',
                observed_peak: 12,
                recommended: 15,
                recommended_upper: 20,
                available: null,
              },
            ],
          };
        return { items: [], next_offset: null };
      }
    );
    render(() => (
      <OwnerAdminProvider
        client={mockClient({ readDomain })}
        initialSection="capacity"
      >
        <OwnerAdminRoot />
      </OwnerAdminProvider>
    ));
    expect(
      await screen.findByRole('rowheader', { name: 'Запросы в минуту' })
    ).toBeTruthy();
    expect(
      readDomain.mock.calls
        .filter((call) => call[2] === 'capacity')
        .map((call) => call[3])
    ).toEqual([{ view: 'forecast', provider: 'openai', models: ['gpt-test'] }]);
    const usage = screen.getByRole('tab', { name: 'Модели и расход' });
    expect(usage.getAttribute('aria-selected')).toBe('true');
    expect(
      screen
        .getByRole('button', { name: 'Мощность' })
        .getAttribute('aria-current')
    ).toBe('true');
    fireEvent.click(screen.getByRole('button', { name: 'Расход' }));
    expect(await screen.findByRole('heading', { name: 'Расход' })).toBeTruthy();
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => new Response(null, { status: 403 }))
    );
    fireEvent.keyDown(usage, { key: 'End' });
    const audit = screen.getByRole('tab', { name: 'Журнал' });
    expect(document.activeElement).toBe(audit);
    expect(audit.getAttribute('aria-selected')).toBe('true');
    fireEvent.keyDown(audit, { key: 'ArrowUp' });
    const monitoring = screen.getByRole('tab', { name: 'Мониторинг' });
    expect(document.activeElement).toBe(monitoring);
    expect(monitoring.getAttribute('aria-selected')).toBe('true');
    fireEvent.click(screen.getByRole('button', { name: 'Сервер и Grafana' }));
    expect((await screen.findByRole('alert')).textContent).toContain('403');
  });
});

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
        <Directory search="" section="people" />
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

  it('distinguishes built-in chat models, API policy, and an unavailable projection', async () => {
    const page = {
      ...ACCOUNTS_PAGE,
      items: ACCOUNTS_PAGE.items.map((item, i) => ({
        ...item,
        entitlement: {
          plan_tier: i === 0 ? 'free' : 'business',
          subscribed: i !== 0,
          source: i === 0 ? 'default' : 'manual',
        },
      })),
    };
    const client = mockClient({
      readDomain: async (_ctx, _csrf, domain, query) => {
        if (domain !== 'policy') return page;
        return query.account_id === 'acc-alice'
          ? {
              account_id: 'acc-alice',
              access_version: 3,
              rights: [
                {
                  user_id: 'profile-a',
                  channel: 'external',
                  model: 'gateway/api-model',
                  access: 'free',
                  limits: [
                    {
                      scope: 'account',
                      period: 'day',
                      metric: 'requests',
                      value: 25,
                    },
                  ],
                },
                {
                  user_id: 'profile-a',
                  channel: 'external',
                  model: 'gateway/unpriced-model',
                  access: 'deny',
                  reason: 'price_unknown',
                  limits: [],
                },
              ],
            }
          : {};
      },
    });
    renderPeople(client);
    fireEvent.click(await screen.findByText('Алиса'));
    const chat = await screen.findByRole('region', { name: 'Модели чата' });
    expect(screen.getByText(/\$.*за календарный месяц/)).toBeTruthy();
    expect(within(chat).getByText('Rox R1 Max')).toBeTruthy();
    expect(within(chat).queryByText('GPT-6.2 Sol')).toBeNull();
    const api = screen.getByRole('region', { name: 'Политика API' });
    expect(await within(api).findByText('gateway/api-model')).toBeTruthy();
    expect(within(api).getByText('25 запросов · сутки · аккаунт')).toBeTruthy();
    expect(within(api).getByText('Цена не подтверждена')).toBeTruthy();
    expect(within(api).queryByText('Запрещено')).toBeNull();
    expect(within(api).queryByText('Rox R1 Max')).toBeNull();

    fireEvent.click(screen.getByText('Борис'));
    const paidChat = await screen.findByRole('region', { name: 'Модели чата' });
    expect(await within(paidChat).findByText('GPT-6.2 Sol')).toBeTruthy();
    const paidApi = screen.getByRole('region', { name: 'Политика API' });
    expect(await within(paidApi).findByText('Недоступно')).toBeTruthy();
    expect(within(paidApi).queryByText('gateway/api-model')).toBeNull();
  });

  it('shows the selected account live remaining quotas, and unavailable instead of zero', async () => {
    let quotaRead: unknown = {
      account_id: 'acc-alice',
      quota_state: 'live',
      quotas: {
        aiPaused: false,
        pools: [
          {
            familyLabel: 'Семейство Claude',
            unit: 'usd',
            windowKind: '5h',
            limitAmount: 2.5,
            usedAmount: 2,
            remainingAmount: 0.5,
            resetAt: null,
            fallbackActive: false,
          },
        ],
      },
    };
    const quotaQueries: Record<string, unknown>[] = [];
    const client = mockClient({
      readDomain: async (_ctx, _csrf, domain, query) => {
        if (domain !== 'allocations') return ACCOUNTS_PAGE;
        quotaQueries.push(query);
        return quotaRead;
      },
    });
    renderPeople(client);
    await waitFor(() => {
      expect(screen.getByText('Алиса')).toBeTruthy();
    });
    fireEvent.click(screen.getByText('Алиса'));
    const quotas = await screen.findByRole('region', {
      name: 'Остатки лимитов моделей',
    });
    await waitFor(() => {
      expect(within(quotas).getByText('Семейство Claude')).toBeTruthy();
    });
    const cells = within(quotas)
      .getAllByRole('cell')
      .map((cell) => cell.textContent?.trim());
    expect(cells.slice(1, 4)).toEqual(['0.5 usd', '2.5 usd', '5h']);
    expect(quotaQueries).toEqual([
      { view: 'account_quotas', account_id: 'acc-alice' },
    ]);

    // Core down: the server sends no amounts and the card must not invent any.
    quotaRead = {
      account_id: 'acc-boris',
      quota_state: 'unavailable',
      quotas: null,
    };
    fireEvent.click(screen.getByText('Борис'));
    await waitFor(() => {
      const region = screen.getByRole('region', {
        name: 'Остатки лимитов моделей',
      });
      expect(within(region).getByRole('status')).toBeTruthy();
      expect(within(region).queryAllByRole('cell')).toHaveLength(0);
    });
    expect(quotaQueries.at(-1)).toEqual({
      view: 'account_quotas',
      account_id: 'acc-boris',
    });
  });

  it('shows the last 20 request traces independently of live quotas', async () => {
    const liveQuotas = {
      aiPaused: false,
      pools: [
        {
          familyLabel: 'Семейство Claude',
          unit: 'usd',
          windowKind: '5h',
          limitAmount: 2.5,
          remainingAmount: 0.5,
        },
      ],
    };
    const fallbackTrace = {
      at: '2026-12-21T10:00:00Z',
      modelRequested: 'claude-large',
      modelServed: 'free-small',
      servedPoolId: 'pool-free',
      fallbackReason: 'user_window_exhausted',
      state: 'settled',
      // Never part of the contract; must not reach the screen even if sent.
      requestId: 'req-secret',
      inputTokens: 1234,
    };
    const reads: Record<string, unknown> = {
      // Quotas down, trace live.
      'acc-alice': {
        account_id: 'acc-alice',
        quota_state: 'unavailable',
        quotas: null,
        request_trace_state: 'live',
        request_traces: [
          fallbackTrace,
          ...Array.from({ length: 20 }, (_, i) => ({
            at: `2026-12-21T09:00:${String(i).padStart(2, '0')}Z`,
            modelRequested: 'claude-large',
            modelServed: 'claude-large',
            servedPoolId: 'pool-claude',
            fallbackReason: null,
            state: 'settled',
          })),
        ],
      },
      // Trace missing entirely (older server): quotas stay available.
      'acc-boris': {
        account_id: 'acc-boris',
        quota_state: 'live',
        quotas: liveQuotas,
      },
    };
    const client = mockClient({
      readDomain: async (_ctx, _csrf, domain, query) =>
        domain === 'allocations'
          ? reads[(query as { account_id: string }).account_id]
          : ACCOUNTS_PAGE,
    });
    renderPeople(client);
    await waitFor(() => {
      expect(screen.getByText('Алиса')).toBeTruthy();
    });
    fireEvent.click(screen.getByText('Алиса'));
    const traces = await screen.findByRole('region', {
      name: 'Последние запросы к моделям',
    });
    const rows = within(traces).getAllByRole('row').slice(1);
    expect(rows).toHaveLength(20);
    expect(
      within(rows[0])
        .getAllByRole('cell')
        .map((cell) => cell.textContent?.trim())
    ).toEqual([
      '21 дек. 2026 г., 10:00 UTC',
      'claude-large',
      'free-small',
      'pool-free',
      'Личный лимит исчерпан',
      'Завершён',
    ]);
    // Seconds are not shown; the source value stays on the element.
    expect(rows[19].querySelector('time')?.dateTime).toBe(
      '2026-12-21T09:00:18Z'
    );
    expect(traces.textContent).not.toContain('req-secret');
    expect(traces.textContent).not.toContain('1234');
    const quotasDown = screen.getByRole('region', {
      name: 'Остатки лимитов моделей',
    });
    expect(within(quotasDown).getByRole('status')).toBeTruthy();
    expect(within(quotasDown).queryAllByRole('cell')).toHaveLength(0);

    fireEvent.click(screen.getByText('Борис'));
    await waitFor(() => {
      const quotas = screen.getByRole('region', {
        name: 'Остатки лимитов моделей',
      });
      expect(within(quotas).getByText('Семейство Claude')).toBeTruthy();
      const region = screen.getByRole('region', {
        name: 'Последние запросы к моделям',
      });
      expect(within(region).getByRole('status').textContent).toContain(
        'Недоступно'
      );
      expect(within(region).queryAllByRole('cell')).toHaveLength(0);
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
        <Directory search={search()} section="people" />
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
      return null;
    }
    const client = mockClient({
      readDomain: async () => ACCOUNTS_PAGE,
    });
    render(() => (
      <OwnerAdminProvider client={client} initialSection="people">
        <CloseProbe />
        <Directory search="" section="people" />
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
      expect(screen.getByText('Шлюз моделей')).toBeTruthy();
    });
    const row = within(
      screen.getByRole('listbox', { name: 'Сервисы' })
    ).getByRole('option');
    expect(row.textContent).toContain('не измеряется');
    expect(row.textContent).toContain('Нет данных');
    // Neither a zero nor a failure stands in for the missing source.
    expect(row.textContent).not.toMatch(/0|Сбой/);
  });
});

describe('bots’ spend', () => {
  it('stands apart from the ledger’s total and says what has no price', async () => {
    const asked: Record<string, unknown>[] = [];
    const client = mockClient({
      readDomain: async (_ctx, _csrf, _domain, query) => {
        if (query.view === 'bots_spend') {
          asked.push(query);
          return { cost_usd: 7.25, calls: 40, unpriced_calls: 3 };
        }
        return {
          items: [{ usage_id: 1, model: 'chat-model', cost_usd: 2 }],
          next_offset: null,
        };
      },
    });
    render(() => (
      <OwnerAdminProvider client={client} initialSection="spend">
        <Usage search="" />
      </OwnerAdminProvider>
    ));

    const bots = (await screen.findByText('7,25 $')).closest('dd');
    expect(bots?.textContent).toContain('без цены: 3');
    const total = await screen.findByText('Стоимость', { selector: 'dt' });
    expect(total.nextElementSibling?.textContent).toBe('2,00 $');

    // The console opens on seven days.
    const [window] = asked;
    if (!window) throw new Error('The bots’ spend was not read');
    expect(
      Date.parse(String(window.until)) - Date.parse(String(window.from))
    ).toBe(7 * 24 * 3_600_000);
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
