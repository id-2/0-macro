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
  free_fallback_pool_id: 'pool_free_models',
  total_fallback_requests_24h: 8,
  pools: [
    {
      pool_id: 'pool_claude_max',
      name: 'Claude Max',
      pool_role: 'primary',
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
        used: 30,
        remaining: 60,
        allocated: 120,
        overcommit_pct: 133,
        overcommit_state: 'pooled_ok',
      },
    },
  ],
  accounts: [
    {
      account_id: '00000000-0000-0000-0000-000000000011',
      status: 'active',
      handle: 'alice',
      plan_tier: 'pro',
      allocations: [
        {
          pool_id: 'pool_claude_max',
          mode: 'pooled_cap',
          limit_amount: 60,
          active_boost: 0,
          total_limit: 60,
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

describe('SupplyPools', () => {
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

    fireEvent.click(screen.getByText('429 Cooldown'));
    await waitFor(() => {
      expect(
        screen.getByText('Перевести «Claude Max #1» в 429 cooldown')
      ).toBeTruthy();
    });
    fireEvent.click(
      screen.getByText('Перевести «Claude Max #1» в 429 cooldown')
    );
    await waitFor(() => {
      expect(previewSpy).toHaveBeenCalledTimes(1);
    });
  });
});

describe('AllocationsMatrix', () => {
  it('shows pooled overcommit metrics, Free Pool status on exhausted user, and queues boost preview', async () => {
    const previewSpy = vi.fn(mockClient().previewCommand);
    const client = mockClient({ previewCommand: previewSpy });

    render(() => (
      <OwnerAdminProvider client={client} initialSection="allocations">
        <AllocationsMatrix search="" />
      </OwnerAdminProvider>
    ));

    await waitFor(() => {
      expect(screen.getByText('@alice')).toBeTruthy();
      expect(screen.getByText('В Free Pool')).toBeTruthy();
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
