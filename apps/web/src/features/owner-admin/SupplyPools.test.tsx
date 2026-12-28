import { selectOptions } from '@app/features/settings/tests/select-helpers';
/** @vitest-environment jsdom */
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Admins } from './Admins';
import { AllocationsMatrix } from './AllocationsMatrix';
import type {
  AllocationsMatrixResponse,
  OwnerAdminClient,
  OwnerCommand,
  PlatformAdminsResponse,
  SupplyDashboard,
  TeamLimitsResponse,
} from './client';
import { OwnerAdminProvider } from './OwnerAdmin';
import { SupplyPools } from './SupplyPools';
import { TeamLimits } from './TeamLimits';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const SUPPLY_FIXTURE: SupplyDashboard = {
  telemetry_state: 'live',
  free_fallback_pool_id: 'pool_free_models',
  total_fallback_requests_24h: 8,
  pools: [
    {
      pool_id: 'pool_claude_max',
      name: 'Claude Max',
      pool_role: 'primary',
      telemetry_live: true,
      pool_kind: 'subscription',
      unit: 'ru',
      window_kind: '5h',
      routing_strategy: 'least_used',
      target_overcommit_pct: 140,
      safe_buffer_pct: 10,
      fallback_pool_id: 'pool_free_models',
      fallback_on_user_quota: true,
      fallback_on_pool_exhausted: true,
      fallback_on_429: true,
      enabled: true,
      healthy_sources: 1,
      assigned_accounts: 2,
      fallback_requests_24h: 8,
      capacity: {
        raw_cap: 100,
        effective_cap: 90,
        used: 30,
        remaining: 60,
        allocated: 120,
        overcommit_pct: 133,
        overcommit_state: 'pooled_ok',
      },
      sources: [
        {
          source_id: '00000000-0000-0000-0000-000000000101',
          pool_id: 'pool_claude_max',
          provider: 'claude_max',
          source_kind: 'subscription',
          route_provider: 'claude-managed',
          telemetry_live: true,
          display_name: 'Claude Max #1',
          secret_hint: 'oauth:main',
          models: ['claude-sonnet-4'],
          hard_cap_amount: 100,
          used_in_window: 30,
          max_concurrency: 2,
          priority: 100,
          status: 'healthy',
        },
      ],
    },
    {
      pool_id: 'pool_free_models',
      name: 'Бесплатные модели (Fallback)',
      pool_role: 'fallback_free',
      pool_kind: 'free_upstream',
      unit: 'rpm',
      window_kind: 'unlimited',
      routing_strategy: 'priority_order',
      target_overcommit_pct: 100,
      safe_buffer_pct: 0,
      fallback_pool_id: null,
      fallback_on_user_quota: false,
      fallback_on_pool_exhausted: false,
      fallback_on_429: false,
      soft_rpm_per_user: 12,
      enabled: true,
      healthy_sources: 1,
      assigned_accounts: 0,
      fallback_requests_24h: 0,
      capacity: {
        raw_cap: 1,
        effective_cap: 1,
        used: 0,
        remaining: 1,
        allocated: 0,
        overcommit_pct: 0,
        overcommit_state: 'guaranteed',
      },
      sources: [
        {
          source_id: '00000000-0000-0000-0000-000000000201',
          pool_id: 'pool_free_models',
          provider: 'gemini_free',
          source_kind: 'free_upstream',
          display_name: 'Gemini Flash Free',
          secret_hint: 'free:gemini',
          models: ['google/gemini-2.5-flash:free'],
          hard_cap_amount: 0,
          used_in_window: 0,
          max_concurrency: 10,
          priority: 10,
          status: 'healthy',
        },
      ],
    },
  ],
};

const MATRIX_FIXTURE: AllocationsMatrixResponse = {
  pools: [
    {
      pool_id: 'pool_claude_max',
      name: 'Claude Max',
      pool_kind: 'subscription',
      unit: 'ru',
      window_kind: '5h',
      target_overcommit_pct: 140,
      safe_buffer_pct: 10,
      fallback_pool_id: 'pool_free_models',
      enabled: true,
      capacity: {
        raw_cap: 100,
        effective_cap: 90,
        allocated: 120,
        overcommit_pct: 133,
        overcommit_state: 'pooled_ok',
      },
    },
  ],
  usage_state: 'unavailable',
  next_after: null,
  accounts: [
    {
      account_id: '00000000-0000-0000-0000-000000000011',
      status: 'active',
      handle: 'alice',
      plan_tier: 'premium',
      allocations: [
        {
          pool_id: 'pool_claude_max',
          mode: 'pooled_cap',
          has_override_row: true,
          limit_amount: 60,
          effective_mode: 'pooled_cap',
          effective_source: 'override',
          effective_limit: 60,
          allow_free_fallback: true,
          active_boost: 0,
          total_limit: 60,
          // Amounts a stale server could still send; trusted only when live.
          used_in_window: 60,
          remaining: 0,
          fallback_requests_24h: 4,
          ai_paused: false,
        },
      ],
    },
  ],
  presets: [],
};

const TEAM_LIMITS_FIXTURE: TeamLimitsResponse = {
  available_apps: ['mail', 'calendar', 'chats', 'agents', 'storage', 'kb'],
  teams: [
    {
      team_id: '00000000-0000-0000-0000-000000000077',
      name: 'Core Engineering',
      member_count: 6,
      limits: {
        max_members: 15,
        ai_budget_usd_month: 250,
        ai_ru_limit_window: 120,
        storage_quota_gb: 500,
        max_active_routines: 20,
        max_custom_agents: 8,
        max_mailboxes: 10,
        max_api_keys: 25,
        enabled_apps: ['mail', 'calendar', 'chats', 'agents', 'storage', 'kb'],
        fallback_to_free_pool: true,
      },
    },
  ],
};

const ADMINS_FIXTURE: PlatformAdminsResponse = {
  bootstrap_email: 'hi@rox.one',
  active_owner_count: 1,
  admins: [
    {
      admin_id: '00000000-0000-0000-0000-000000000001',
      email: 'hi@rox.one',
      role: 'owner',
      active: true,
      note: 'bootstrap owner',
      granted_at: '2026-12-21T00:00:00Z',
    },
  ],
};

function mockClient(
  overrides: Partial<OwnerAdminClient> = {}
): OwnerAdminClient {
  return {
    fetchSession: async () => ({
      owner_account_id: 'owner-1',
      csrf_token: 'csrf-1',
    }),
    readDomain: async (_ctx, _csrf, domain) => {
      if (domain === 'supply') return SUPPLY_FIXTURE;
      if (domain === 'allocations') return MATRIX_FIXTURE;
      if (domain === 'team_limits') return TEAM_LIMITS_FIXTURE;
      if (domain === 'admins') return ADMINS_FIXTURE;
      return { items: [], next_offset: null };
    },
    fetchAudit: async () => ({ events: [], next_before: null }),
    previewCommand: async (_ctx, _csrf, command) => ({
      preview_id: 'prev-1',
      command,
      version: 1,
      challenge: 'chal',
      rp_id: 'app.rox.one',
      user_verification: 'required',
      allow_credentials: [],
      expires_at: '2026-12-21T01:00:00Z',
      before: null,
      after: command.action,
    }),
    executeCommand: async (_ctx, _csrf, input) => ({
      command_id: input.command.command_id,
      target_id: 'target-1',
      generation: 1,
    }),
    downloadExport: async () => ({}),
    ...overrides,
  };
}

const USD_POOL: SupplyDashboard['pools'][number] = {
  pool_id: 'pool_openai_api',
  name: 'OpenAI API',
  pool_role: 'primary',
  telemetry_live: true,
  pool_kind: 'api_key',
  unit: 'usd',
  window_kind: '30d',
  routing_strategy: 'priority_order',
  target_overcommit_pct: 100,
  safe_buffer_pct: 0,
  fallback_pool_id: null,
  fallback_on_user_quota: false,
  fallback_on_pool_exhausted: false,
  fallback_on_429: false,
  enabled: true,
  sources: [
    {
      source_id: '00000000-0000-0000-0000-000000000301',
      pool_id: 'pool_openai_api',
      provider: 'openai_api',
      source_kind: 'api_key',
      route_provider: 'openai-main',
      telemetry_live: true,
      max_request_micro_usd: 25_000,
      daily_cap_usd: 12.5,
      monthly_cap_usd: null,
      live_daily_cap_usd: 12.5,
      live_monthly_cap_usd: null,
      display_name: 'OpenAI Main',
      secret_hint: 'sk-…main',
      models: ['gpt-5'],
      hard_cap_amount: 50,
      used_in_window: 4,
      max_concurrency: 4,
      priority: 1,
      status: 'healthy',
    },
  ],
};

async function openUsdSourceEditor() {
  const previewCommand = vi.fn(mockClient().previewCommand);
  render(() => (
    <OwnerAdminProvider
      client={mockClient({
        previewCommand,
        readDomain: async () => ({ ...SUPPLY_FIXTURE, pools: [USD_POOL] }),
      })}
      initialSection="supply"
    >
      <SupplyPools search="" />
    </OwnerAdminProvider>
  ));
  const edit = await screen.findByRole('button', {
    name: 'Изменить источник OpenAI Main',
  });
  fireEvent.click(edit);
  const stagedInput = () => {
    const action = previewCommand.mock.calls[0][2].action;
    if (action.kind !== 'change') throw new Error('expected a change');
    return action.input;
  };
  return {
    previewCommand,
    stagedInput,
    daily: screen.getByLabelText(
      'Потолок расхода источника за 24 часа, USD'
    ) as HTMLInputElement,
    monthly: screen.getByLabelText(
      'Потолок расхода источника за 30 дней, USD'
    ) as HTMLInputElement,
    save: screen.getByRole('button', {
      name: 'Сохранить источник «OpenAI Main»',
    }) as HTMLButtonElement,
  };
}

describe('SupplyPools', () => {
  it('shows stored and enforced USD window ceilings and keeps them on an unrelated edit', async () => {
    const { previewCommand, stagedInput, daily, monthly, save } =
      await openUsdSourceEditor();
    expect(
      screen.getByText('Потолки: 24 ч — $12.5, 30 дн — не задан')
    ).toBeTruthy();
    expect(
      screen.getByText('В шлюзе: 24 ч — $12.5, 30 дн — не задан')
    ).toBeTruthy();
    expect(daily.value).toBe('12.5');
    expect(monthly.value).toBe('');
    fireEvent.input(screen.getByLabelText('Приоритет источника'), {
      target: { value: '2' },
    });
    fireEvent.click(save);
    await waitFor(() => expect(previewCommand).toHaveBeenCalledOnce());
    const input = stagedInput();
    expect(input).toMatchObject({ action: 'upsert_source', priority: 2 });
    expect(input).not.toHaveProperty('daily_cap_usd');
    expect(input).not.toHaveProperty('monthly_cap_usd');
  });

  it('clears a USD 24h ceiling with null and sets the 30d one separately', async () => {
    const { previewCommand, stagedInput, daily, monthly, save } =
      await openUsdSourceEditor();
    fireEvent.input(monthly, { target: { value: '0.01' } });
    expect(screen.getByText(/превышает потолок за 30 дн/)).toBeTruthy();
    expect(save.disabled).toBe(true);
    fireEvent.input(monthly, { target: { value: '0.0000001' } });
    expect(
      screen.getByText(/Потолок за 30 дн — положительная сумма/)
    ).toBeTruthy();
    fireEvent.input(monthly, { target: { value: '300' } });
    fireEvent.input(daily, { target: { value: '' } });
    fireEvent.click(save);
    await waitFor(() => expect(previewCommand).toHaveBeenCalledOnce());
    expect(stagedInput()).toMatchObject({
      daily_cap_usd: null,
      monthly_cap_usd: 300,
    });
  });

  it('labels an unmatched route as configuration only even when other pools are live', async () => {
    const draft = SUPPLY_FIXTURE.pools[0];
    const client = mockClient({
      readDomain: async () => ({
        ...SUPPLY_FIXTURE,
        pools: [
          {
            ...draft,
            telemetry_live: false,
            capacity: undefined,
            healthy_sources: undefined,
          },
        ],
      }),
    });
    render(() => (
      <OwnerAdminProvider client={client} initialSection="supply">
        <SupplyPools search="" />
      </OwnerAdminProvider>
    ));
    await waitFor(() =>
      expect(screen.getByText('Настроен · состояние неизвестно')).toBeTruthy()
    );
    expect(screen.getByText(/Остаток неизвестен/)).toBeTruthy();
    expect(screen.queryByText(/Овербукинг/)).toBeNull();
  });
  it('rejects fractional concurrency and stages a free-source priority without a credential', async () => {
    const previewCommand = vi.fn(mockClient().previewCommand);
    render(() => (
      <OwnerAdminProvider
        client={mockClient({ previewCommand })}
        initialSection="supply"
      >
        <SupplyPools search="" />
      </OwnerAdminProvider>
    ));
    await waitFor(() => screen.getByText('Gemini Flash Free'));
    fireEvent.click(
      screen.getByRole('button', {
        name: 'Изменить источник Gemini Flash Free',
      })
    );
    const concurrency = screen.getByLabelText('Макс. параллельность');
    fireEvent.input(concurrency, { target: { value: '1.5' } });
    expect(screen.getByText(/целое число от 1 до 200/)).toBeTruthy();
    expect(previewCommand).not.toHaveBeenCalled();
    fireEvent.input(concurrency, { target: { value: '10' } });
    fireEvent.input(screen.getByLabelText('Приоритет источника'), {
      target: { value: '3' },
    });
    fireEvent.click(
      screen.getByRole('button', {
        name: 'Сохранить источник «Gemini Flash Free»',
      })
    );
    await waitFor(() => expect(previewCommand).toHaveBeenCalledOnce());
    expect(previewCommand.mock.calls[0][2].action).toMatchObject({
      kind: 'change',
      domain: 'supply',
      input: {
        action: 'upsert_source',
        source_id: '00000000-0000-0000-0000-000000000201',
        priority: 3,
      },
    });
    const action = previewCommand.mock.calls[0][2].action;
    if (action.kind !== 'change') throw new Error('expected a change');
    expect(action.input).not.toHaveProperty('secret_input');
    // Spend windows belong to USD pools only.
    expect(action.input).not.toHaveProperty('daily_cap_usd');
    expect(action.input).not.toHaveProperty('monthly_cap_usd');
  });

  it('previews a direct Rox free source with an ordinary model ID', async () => {
    const previewCommand = vi.fn(mockClient().previewCommand);
    const pool = SUPPLY_FIXTURE.pools.find(
      (row) => row.pool_kind === 'free_upstream'
    )!;
    render(() => (
      <OwnerAdminProvider
        client={mockClient({ previewCommand })}
        initialSection="supply"
      >
        <SupplyPools search="" />
      </OwnerAdminProvider>
    ));

    const add = await screen.findByRole('button', {
      name: `Добавить источник в ${pool.name}`,
    });
    fireEvent.click(add);
    const providers = selectOptions(
      screen.getByLabelText('Провайдер источника')
    );
    expect(providers.getAllByRole('option')).not.toHaveLength(0);
    expect(providers.queryByRole('option', { name: /OpenRouter/ })).toBeNull();
    const fields = {
      'UUID подключения в шлюзе': '00000000-0000-0000-0000-000000000211',
      'Имя маршрута в шлюзе': 'openai-compatible-rox-free',
      'Название источника': 'Rox резерв',
      'Модели источника': 'rox/model',
      'Хардкап источника': '10',
    };
    for (const [label, value] of Object.entries(fields)) {
      fireEvent.input(screen.getByLabelText(label), { target: { value } });
    }
    const save = screen.getByRole('button', {
      name: 'Добавить источник «Rox резерв»',
    }) as HTMLButtonElement;
    expect(save.disabled).toBe(true);
    fireEvent.click(
      screen.getByLabelText('Провайдер тарифицирует запросы по нулевой ставке')
    );
    fireEvent.click(save);
    await waitFor(() => expect(previewCommand).toHaveBeenCalledOnce());
    expect(previewCommand.mock.calls[0][2].action).toMatchObject({
      input: {
        provider: 'custom_openai',
        source_kind: 'free_upstream',
        route_provider: 'openai-compatible-rox-free',
        models: ['rox/model'],
        zero_provider_tariff: true,
      },
    });
  });

  it('will not admit a paid model when editing a legacy free source', async () => {
    const previewCommand = vi.fn(mockClient().previewCommand);
    const dashboard = structuredClone(SUPPLY_FIXTURE);
    const pool = dashboard.pools.find(
      (row) => row.pool_kind === 'free_upstream'
    )!;
    const source = pool.sources[0];
    source.provider = 'openrouter_free';
    source.zero_provider_tariff = true;
    render(() => (
      <OwnerAdminProvider
        client={mockClient({
          previewCommand,
          readDomain: async () => dashboard,
        })}
        initialSection="supply"
      >
        <SupplyPools search="" />
      </OwnerAdminProvider>
    ));
    fireEvent.click(
      await screen.findByRole('button', {
        name: `Изменить источник ${source.display_name}`,
      })
    );
    const save = screen.getByRole('button', {
      name: `Сохранить источник «${source.display_name}»`,
    }) as HTMLButtonElement;
    const models = screen.getByLabelText('Модели источника');
    fireEvent.input(models, { target: { value: 'openai/gpt-4o' } });
    expect(save.disabled).toBe(true);
    expect(previewCommand).not.toHaveBeenCalled();

    fireEvent.input(models, { target: { value: source.models[0] } });
    fireEvent.click(save);
    await waitFor(() => expect(previewCommand).toHaveBeenCalledOnce());
    expect(previewCommand.mock.calls[0][2].action).toMatchObject({
      input: { provider: 'openrouter_free', models: source.models },
    });
  });

  it('requires a zero tariff assertion before binding a free route', async () => {
    const previewCommand = vi.fn(mockClient().previewCommand);
    render(() => (
      <OwnerAdminProvider
        client={mockClient({ previewCommand })}
        initialSection="supply"
      >
        <SupplyPools search="" />
      </OwnerAdminProvider>
    ));
    await waitFor(() =>
      screen.getByRole('button', {
        name: 'Изменить источник Gemini Flash Free',
      })
    );
    fireEvent.click(
      screen.getByRole('button', {
        name: 'Изменить источник Gemini Flash Free',
      })
    );
    fireEvent.input(screen.getByLabelText('Имя маршрута в шлюзе'), {
      target: { value: 'gemini-free-test' },
    });
    const save = screen.getByRole('button', {
      name: 'Сохранить источник «Gemini Flash Free»',
    }) as HTMLButtonElement;
    expect(save.disabled).toBe(true);
    expect(previewCommand).not.toHaveBeenCalled();
    fireEvent.click(
      screen.getByLabelText('Провайдер тарифицирует запросы по нулевой ставке')
    );
    fireEvent.click(save);
    await waitFor(() => expect(previewCommand).toHaveBeenCalledOnce());
    expect(previewCommand.mock.calls[0][2].action).toMatchObject({
      input: { route_provider: 'gemini-free-test', zero_provider_tariff: true },
    });
  });

  it('keeps pool rate and fallback trigger settings in the authorized preview', async () => {
    const previewCommand = vi.fn(mockClient().previewCommand);
    render(() => (
      <OwnerAdminProvider
        client={mockClient({ previewCommand })}
        initialSection="supply"
      >
        <SupplyPools search="" />
      </OwnerAdminProvider>
    ));
    await waitFor(() =>
      screen.getByRole('button', {
        name: 'Настроить пул Бесплатные модели (Fallback)',
      })
    );
    fireEvent.click(
      screen.getByRole('button', {
        name: 'Настроить пул Бесплатные модели (Fallback)',
      })
    );
    expect(
      (
        screen.getByLabelText(
          'Запросов в минуту на аккаунт'
        ) as HTMLInputElement
      ).value
    ).toBe('12');
    fireEvent.input(screen.getByLabelText('Запросов в минуту на аккаунт'), {
      target: { value: '20' },
    });
    fireEvent.click(
      screen.getByRole('button', {
        name: 'Сохранить пул «Бесплатные модели (Fallback)»',
      })
    );
    await waitFor(() => expect(previewCommand).toHaveBeenCalledOnce());
    expect(previewCommand.mock.calls[0][2].action).toMatchObject({
      kind: 'change',
      domain: 'supply',
      input: {
        action: 'upsert_pool',
        pool_id: 'pool_free_models',
        soft_rpm_per_user: 20,
        fallback_on_429: false,
      },
    });
  });
  it('renders dedicated free-model fallback pool, primary overcommit pool, and queues 429 cooldown preview', async () => {
    const previewSpy = vi.fn(mockClient().previewCommand);
    const client = mockClient({ previewCommand: previewSpy });

    render(() => (
      <OwnerAdminProvider client={client} initialSection="supply">
        <SupplyPools search="" />
      </OwnerAdminProvider>
    ));

    await waitFor(() => {
      expect(
        screen.getByRole('heading', { name: 'Бесплатные модели (Fallback)' })
      ).toBeTruthy();
      expect(screen.getByText('Claude Max #1')).toBeTruthy();
      expect(screen.getByText(/Овербукинг 133%/)).toBeTruthy();
    });

    fireEvent.click(screen.getByText('Пауза на 45 минут'));
    await waitFor(() => {
      expect(
        screen.getByText('Поставить «Claude Max #1» на паузу на 45 минут')
      ).toBeTruthy();
    });
    fireEvent.click(
      screen.getByText('Поставить «Claude Max #1» на паузу на 45 минут')
    );
    await waitFor(() => {
      expect(previewSpy).toHaveBeenCalledTimes(1);
    });
  });
});

describe('AllocationsMatrix', () => {
  it('loads and edits a tariff preset without using the active routine authorization', async () => {
    const original = mockClient();
    const readDomain = vi.fn<OwnerAdminClient['readDomain']>(async (...args) =>
      args[2] === 'allocations' && args[3].view === 'presets'
        ? {
            presets: [
              {
                tier: 'premium',
                pool_id: 'pool_claude_max',
                limit_amount: 45,
                allow_free_fallback: true,
              },
            ],
          }
        : original.readDomain(...args)
    );
    const previewCommand = vi.fn<OwnerAdminClient['previewCommand']>(
      async (...args) => ({
        ...(await original.previewCommand(...args)),
        requires_assertion: false,
      })
    );
    const executeCommand = vi.fn<OwnerAdminClient['executeCommand']>(
      original.executeCommand
    );
    const client = mockClient({
      fetchSession: async () => ({
        owner_account_id: 'owner-1',
        csrf_token: 'csrf-1',
        sudo_expires_at: new Date(Date.now() + 60_000).toISOString(),
      }),
      readDomain,
      previewCommand,
      executeCommand,
    });
    render(() => (
      <OwnerAdminProvider client={client} initialSection="allocations">
        <AllocationsMatrix search="" />
      </OwnerAdminProvider>
    ));
    await waitFor(() => screen.getByText('@alice'));
    fireEvent.click(screen.getByRole('button', { name: 'Шаблоны тарифов' }));
    const edit = await screen.findByRole('button', {
      name: 'Изменить шаблон Pro · Claude Max',
    });
    fireEvent.click(edit);
    const limit = (await screen.findByRole('spinbutton', {
      name: 'Лимит шаблона',
    })) as HTMLInputElement;
    expect(limit.value).toBe('45');
    fireEvent.input(limit, { target: { value: '' } });
    const save = screen.getByRole('button', {
      name: 'Сохранить шаблон тарифа',
    }) as HTMLButtonElement;
    expect(save.disabled).toBe(true);
    fireEvent.input(limit, { target: { value: '52.5' } });
    fireEvent.click(screen.getByLabelText('Разрешить бесплатный резерв'));
    fireEvent.click(save);
    await waitFor(() => expect(previewCommand).toHaveBeenCalledOnce());
    expect(previewCommand.mock.calls[0][2].action).toEqual({
      kind: 'change',
      domain: 'allocations',
      input: {
        action: 'upsert_preset',
        tier: 'premium',
        pool_id: 'pool_claude_max',
        limit_amount: 52.5,
        allow_free_fallback: false,
      },
    });
    await waitFor(() => screen.getByText('Предварительный эффект'));
    expect(
      screen.queryByRole('button', {
        name: 'Применить в режиме подтверждённых правок',
      })
    ).toBeNull();
    fireEvent.click(screen.getByLabelText(/Подтверждаю именно/));
    fireEvent.click(screen.getByRole('button', { name: 'Применить с ключом' }));
    await waitFor(() => screen.getByText(/Подтверждение ключом недоступно/));
    expect(executeCommand).not.toHaveBeenCalled();
    expect(
      readDomain.mock.calls.filter((call) => call[3].view === 'presets')
    ).toHaveLength(1);
  });

  it('shows account details and projects overcommit against the full pool, not the visible accounts', async () => {
    render(() => (
      <OwnerAdminProvider client={mockClient()} initialSection="allocations">
        <AllocationsMatrix search="alice" />
      </OwnerAdminProvider>
    ));
    await waitFor(() => screen.getByText('@alice'));
    fireEvent.input(screen.getByLabelText('Лимит alice'), {
      target: { value: '75' },
    });
    expect(screen.getByText(/После правки: 150%/)).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'По аккаунтам' }));
    expect(screen.getByRole('heading', { name: '@alice' })).toBeTruthy();
    expect(screen.getByText('Фиксированный: 60 RU')).toBeTruthy();
    expect(screen.queryByText('В Free Pool')).toBeNull();
  });

  it('shows usage as unavailable when the server does not vouch for it', async () => {
    render(() => (
      <OwnerAdminProvider client={mockClient()} initialSection="allocations">
        <AllocationsMatrix search="" />
      </OwnerAdminProvider>
    ));
    await waitFor(() => screen.getByText('@alice'));
    expect(screen.getByText('Использование: недоступно')).toBeTruthy();
    expect(screen.getByText(/использование пула: недоступно/)).toBeTruthy();
    expect(screen.queryByText('Лимит исчерпан')).toBeNull();
    expect(screen.queryByText(/переключения за 24 ч/)).toBeNull();
    expect(screen.queryByText(/Остаток/)).toBeNull();
  });

  it('shows inherited and share limits as projected, and keeps boosts off blocked cells', async () => {
    const cell = MATRIX_FIXTURE.accounts[0].allocations[0];
    const account = (
      id: string,
      handle: string,
      allocation: Partial<typeof cell>
    ) => ({
      account_id: `00000000-0000-0000-0000-0000000000${id}`,
      status: 'active',
      handle,
      plan_tier: 'premium',
      allocations: [
        {
          ...cell,
          used_in_window: undefined,
          remaining: undefined,
          ...allocation,
        },
      ],
    });
    const client = mockClient({
      readDomain: async () => ({
        ...MATRIX_FIXTURE,
        accounts: [
          account('21', 'bob', {
            mode: 'inherit_preset',
            has_override_row: false,
            limit_amount: 0,
            effective_source: 'preset',
            effective_limit: 45,
            total_limit: 45,
          }),
          account('22', 'carol', {
            mode: 'percent_of_pool',
            limit_amount: 0,
            effective_mode: 'percent_of_pool',
            share_pct: 25,
            effective_limit: 22.5,
            total_limit: 22.5,
          }),
          account('23', 'dave', {
            mode: 'inherit_preset',
            limit_amount: 0,
            effective_mode: 'blocked',
            effective_source: 'none',
            effective_limit: 0,
            total_limit: 0,
            allow_free_fallback: false,
          }),
        ],
      }),
    });
    render(() => (
      <OwnerAdminProvider client={client} initialSection="allocations">
        <AllocationsMatrix search="" />
      </OwnerAdminProvider>
    ));
    await waitFor(() => screen.getByText('@bob'));
    expect(screen.getByText('По тарифу Pro: 45 RU')).toBeTruthy();
    expect((screen.getByLabelText('Лимит bob') as HTMLInputElement).value).toBe(
      '45'
    );
    expect(
      screen.getByText('Доля пула 25% ≈ 22.5 RU от настроенной ёмкости')
    ).toBeTruthy();
    expect(screen.getByText('Нет квоты: для тарифа нет шаблона')).toBeTruthy();
    const boosts = screen.getAllByRole('button', {
      name: '+10 RU буст',
    }) as HTMLButtonElement[];
    expect(boosts.map((button) => button.disabled)).toEqual([
      false,
      false,
      true,
    ]);
  });

  it('pages accounts by the server cursor and returns to the first page', async () => {
    const second = {
      ...MATRIX_FIXTURE.accounts[0],
      account_id: '00000000-0000-0000-0000-000000000012',
      handle: 'erin',
    };
    const readDomain = vi.fn<OwnerAdminClient['readDomain']>(
      async (_ctx, _csrf, _domain, query) =>
        query.after
          ? { ...MATRIX_FIXTURE, accounts: [second], next_after: null }
          : {
              ...MATRIX_FIXTURE,
              next_after: MATRIX_FIXTURE.accounts[0].account_id,
            }
    );
    render(() => (
      <OwnerAdminProvider
        client={mockClient({ readDomain })}
        initialSection="allocations"
      >
        <AllocationsMatrix search="" />
      </OwnerAdminProvider>
    ));
    await waitFor(() => screen.getByText('@alice'));
    const previous = screen.getByRole('button', {
      name: 'Предыдущая страница',
    }) as HTMLButtonElement;
    expect(previous.disabled).toBe(true);
    fireEvent.click(screen.getByRole('button', { name: 'Следующая страница' }));
    await waitFor(() => screen.getByText('@erin'));
    expect(screen.queryByText('@alice')).toBeNull();
    expect(readDomain.mock.calls.at(-1)?.[3]).toEqual({
      view: 'matrix',
      after: MATRIX_FIXTURE.accounts[0].account_id,
      limit: 50,
    });
    expect(
      (
        screen.getByRole('button', {
          name: 'Следующая страница',
        }) as HTMLButtonElement
      ).disabled
    ).toBe(true);
    fireEvent.click(
      screen.getByRole('button', { name: 'Предыдущая страница' })
    );
    await waitFor(() => screen.getByText('@alice'));
    expect(readDomain.mock.calls.at(-1)?.[3]).toEqual({
      view: 'matrix',
      limit: 50,
    });
  });
  it('shows the exhausted limit and actual fallback count, and queues boost preview', async () => {
    const previewSpy = vi.fn(mockClient().previewCommand);
    const client = mockClient({
      previewCommand: previewSpy,
      readDomain: async () => ({ ...MATRIX_FIXTURE, usage_state: 'live' }),
    });

    render(() => (
      <OwnerAdminProvider client={client} initialSection="allocations">
        <AllocationsMatrix search="" />
      </OwnerAdminProvider>
    ));

    await waitFor(() => {
      expect(screen.getByText('@alice')).toBeTruthy();
      expect(screen.getByText('Лимит исчерпан')).toBeTruthy();
      expect(screen.getByText('4 переключения за 24 ч')).toBeTruthy();
      expect(screen.getByText('↳ Бесплатные модели')).toBeTruthy();
    });

    fireEvent.click(screen.getByText('+10 RU буст'));
    await waitFor(() => {
      expect(screen.getByText(/Выдать буст \+10 RU/)).toBeTruthy();
    });
    fireEvent.click(screen.getByText(/Выдать буст \+10 RU/));
    await waitFor(() => {
      expect(previewSpy).toHaveBeenCalledTimes(1);
    });
  });
});

describe('TeamLimits', () => {
  it('renders federated team caps and app toggles and queues save preview', async () => {
    const previewSpy = vi.fn(mockClient().previewCommand);
    const client = mockClient({ previewCommand: previewSpy });

    render(() => (
      <OwnerAdminProvider client={client} initialSection="team_limits">
        <TeamLimits search="" />
      </OwnerAdminProvider>
    ));

    await waitFor(() => {
      expect(
        screen.getByRole('heading', {
          name: 'Лимиты команд (федеративные пространства)',
        })
      ).toBeTruthy();
      expect(screen.getAllByText('Core Engineering').length).toBeGreaterThan(0);
      expect(screen.getByText('База знаний')).toBeTruthy();
    });

    fireEvent.click(
      screen.getByText('Сохранить лимиты для команды «Core Engineering»')
    );
    await waitFor(() => {
      expect(previewSpy).toHaveBeenCalledTimes(1);
    });
  });

  it('sets the bots’ daily limit for everyone, a team and one person', async () => {
    const [team] = TEAM_LIMITS_FIXTURE.teams;
    if (!team) throw new Error('The fixture has no team');
    const sent: OwnerCommand['action'][] = [];
    const client = mockClient({
      readDomain: async (_ctx, _csrf, _domain, query) => ({
        ...TEAM_LIMITS_FIXTURE,
        teams: [{ ...team, bot_daily_limit_micros: 80_000_000 }],
        bot_daily_limit: {
          default_micros: 50_000_000,
          platform_micros: null,
          user: query.bot_limit_user_id
            ? { user_id: query.bot_limit_user_id, limit_micros: null }
            : null,
        },
      }),
      previewCommand: async (ctx, csrf, command) => {
        sent.push(command.action);
        return mockClient().previewCommand(ctx, csrf, command);
      },
    });
    render(() => (
      <OwnerAdminProvider client={client} initialSection="team_limits">
        <TeamLimits search="" />
      </OwnerAdminProvider>
    ));

    const set = async (whom: string, amount: string, button: string) => {
      const input = await screen.findByLabelText<HTMLInputElement>(
        `Лимит ботов ${whom}, $ в день`
      );
      const before = input.value;
      fireEvent.input(input, { target: { value: amount } });
      fireEvent.click(await screen.findByRole('button', { name: button }));
      return before;
    };
    expect(await set('для всех', '60', 'Задать лимит ботов для всех')).toBe('');
    expect(
      await set(
        'для команды «Core Engineering»',
        '',
        'Убрать лимит ботов для команды «Core Engineering»'
      )
    ).toBe('80');
    fireEvent.input(screen.getByLabelText('Почта или ID человека'), {
      target: { value: 'Ann@example.com' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Показать лимит' }));
    await set(
      'для macro|ann@example.com',
      '0',
      'Задать лимит ботов для macro|ann@example.com'
    );

    const change = (target: object, limit_micros: number | null) => ({
      kind: 'change',
      domain: 'team_limits',
      input: { action: 'set_bot_daily_limit', target, limit_micros },
    });
    await waitFor(() => expect(sent).toHaveLength(3));
    expect(sent).toEqual([
      change({ scope: 'platform' }, 60_000_000),
      change({ scope: 'team', team_id: team.team_id }, null),
      change({ scope: 'user', user_id: 'macro|ann@example.com' }, 0),
    ]);
  });
});

describe('Admins', () => {
  it('shows hi@rox.one bootstrap owner and queues grant admin preview for a new email', async () => {
    const previewSpy = vi.fn(mockClient().previewCommand);
    const client = mockClient({ previewCommand: previewSpy });

    render(() => (
      <OwnerAdminProvider client={client} initialSection="admins">
        <Admins />
      </OwnerAdminProvider>
    ));

    await waitFor(() => {
      expect(
        screen.getByRole('heading', { name: 'Доступ в админку' })
      ).toBeTruthy();
      expect(screen.getByText('bootstrap owner')).toBeTruthy();
    });

    const input = screen.getByLabelText('Email нового администратора');
    fireEvent.input(input, { target: { value: 'ops@rox.one' } });

    await waitFor(() => {
      expect(
        screen.getByText('Выдать доступ в админку: ops@rox.one (admin)')
      ).toBeTruthy();
    });
    fireEvent.click(
      screen.getByText('Выдать доступ в админку: ops@rox.one (admin)')
    );
    await waitFor(() => {
      expect(previewSpy).toHaveBeenCalledTimes(1);
    });
  });
});
