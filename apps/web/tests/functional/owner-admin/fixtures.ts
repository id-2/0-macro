/** Invented owner data. Ids are obviously fake and nobody here exists. */

const at = (minutesAgo: number) =>
  new Date(Date.now() - minutesAgo * 60_000).toISOString();
const id = (tail: number) =>
  `00000000-0000-7000-8000-${String(tail).padStart(12, '0')}`;

const PEOPLE = ['anna', 'boris', 'vera', 'gleb', 'dina', 'egor'];

const measured = (
  scenario: string,
  state: string,
  unit: string,
  operations: number,
  rest: object = {}
) => ({
  id: scenario,
  state,
  unit,
  operations,
  source: 'fixture_table',
  errors: null,
  pending: null,
  last_ok_at: operations > 0 ? at(12) : null,
  ...rest,
});
const unknown = (scenario: string, reason: string) => ({
  id: scenario,
  state: 'unknown',
  reason,
});
const service = (name: string, status: string, scenarios: object[]) => ({
  service: name,
  status,
  scenarios,
  observed: { state: 'available', detail: 'fixture detail' },
  queue: { state: 'not_applicable' },
  supported_commands:
    name === 'files'
      ? [
          {
            id: 'team_storage.set_member_contribution_cap',
            executor: 'local:team_storage.set_member_contribution_cap',
          },
        ]
      : [],
});

const incidents = {
  items: [
    {
      place: 'mail.send',
      code: 'failed',
      account_id: id(1),
      username: 'anna',
      errors: 3,
      last_at: at(14),
    },
    {
      place: 'api.webhooks',
      code: 'exhausted',
      account_id: id(2),
      username: null,
      team_id: id(50),
      team_name: 'Мастерская',
      errors: 12,
      last_at: at(90),
    },
    {
      place: 'auth.signin',
      code: 'upstream_unavailable',
      account_id: null,
      username: null,
      errors: 1,
      last_at: at(300),
    },
  ],
  truncated: false,
  covered_places: ['auth.signin', 'mail.send', 'api.webhooks'],
};

const services = {
  generated_at: at(0),
  window_hours: 24,
  gaps: [],
  incidents,
  rows: [
    service('auth', 'available', [
      measured('auth.signin', 'available', 'signins', 48, {
        errors: 0,
        refused: 5,
        people: 31,
      }),
      measured('auth.app_open', 'available', 'people', 64, { people: 64 }),
    ]),
    service('files', 'available', [
      measured('files.documents', 'available', 'documents_changed', 1204, {
        errors: 0,
        people: 40,
      }),
    ]),
    service('mail', 'degraded', [
      measured('mail.receive_imap', 'available', 'sync_rounds', 22, {
        errors: 0,
        pending: 0,
        people: 9,
      }),
      measured('mail.send', 'failing', 'messages', 0, {
        errors: 3,
        pending: 7,
        oldest_pending_at: at(42),
        last_error_at: at(14),
      }),
      measured('mail.receive_outlook', 'idle', 'sync_rounds', 0, { errors: 0 }),
    ]),
    service('agents', 'available', [
      measured('agents.model_calls', 'available', 'model_calls', 3121, {
        p50_ms: 1800,
        p95_ms: 9400,
        people: 25,
      }),
    ]),
    service('calls', 'idle', [measured('calls.finished', 'idle', 'calls', 0)]),
    service('search', 'unknown', [
      unknown('search.queries', 'not_recorded'),
      unknown('search.indexing', 'outside_database'),
    ]),
  ],
};

const usage = (names: string[]) => ({
  items: names.map((name, index) => ({
    name,
    calls: 1200 - index * 390,
    people: 20 - index * 4,
    input_tokens: 48_200_000 - index * 9_000_000,
    output_tokens: 3_100_000 - index * 700_000,
    cost_usd: index === 2 ? null : 41.2 - index * 17,
    unpriced_calls: index === 2 ? 420 : 0,
  })),
  groups: names.length + 2,
  calls: 2610,
  input_tokens: 119_000_000,
  output_tokens: 7_200_000,
  cost_usd: 65.4,
  unpriced_calls: 420,
});

const overview = {
  window_hours: 168,
  since: at(7 * 24 * 60),
  generated_at: at(0),
  people: {
    total: 128,
    active_accounts: 109,
    pending: 11,
    suspended: 2,
    closed: 6,
    created: 14,
    visited: 73,
    connected: 21,
    connected_within_minutes: 65,
    never_seen: 9,
    last_seen_at: at(3),
  },
  workspaces: {
    active: 17,
    archived: 3,
    memberships: 88,
    people: 61,
    largest: [
      { team_id: id(50), name: 'Мастерская', username: 'studio', members: 24 },
      {
        team_id: id(51),
        name: 'Отдел с очень длинным названием для проверки переноса строк',
        username: null,
        members: 13,
      },
      { team_id: id(52), name: 'Семья', username: 'family', members: 4 },
    ],
  },
  usernames: {
    people: 117,
    teams: 12,
    reserved: 2,
    system_reserved: 340,
    retired: 5,
  },
  models: usage(['rox-r1-max', 'claude-sonnet-5', 'gpt-6-luna']),
  features: { unknown: 'too_slow' },
  incidents,
};

const accounts = {
  next_offset: null,
  items: PEOPLE.map((handle, index) => ({
    account_id: id(index + 1),
    handle: index === 4 ? null : handle,
    display_name: index === 4 ? null : `Человек ${index + 1}`,
    status: index === 4 ? 'pending' : 'active',
    created_at: at(60 * 24 * (index + 3)),
    registered_at: at(60 * 24 * (index === 1 ? 400 : index + 3)),
    last_seen_at: index === 4 ? null : at(index * 700 + 10),
    connected: index === 0,
    company_status: 'none',
    teams: index % 2 ? [id(50)] : [],
    workspaces:
      index % 2 ? [{ team_id: id(50), name: 'Мастерская', role: 'admin' }] : [],
    passkeys: index,
    application_keys: [],
    key_operations: [],
    profiles: [
      {
        rox_user_id: `macro|${handle}@example.com`,
        primary: true,
        name: handle,
      },
    ],
    assignments: [
      {
        assignment_id: id(200 + index),
        plan_tier: 'business',
        starts_at: at(60 * 24 * 2),
        ends_at: at(-60 * 24 * 30),
        revoked_at: null,
      },
    ],
  })),
};

const activity = {
  signins: {
    count: 14,
    refused: 2,
    last_at: at(130),
    recorded_since: at(60 * 24 * 3),
  },
  devices: [
    {
      kind: 'ios',
      count: 2,
      registered_at: at(60 * 24 * 90),
      last_used_at: at(200),
    },
    {
      kind: 'android',
      count: 1,
      registered_at: at(60 * 24 * 10),
      last_used_at: null,
    },
  ],
  passkeys: { count: 2, last_used_at: at(130) },
  not_recorded: ['web_client', 'desktop_client'],
};

const spend = {
  next_offset: null,
  people: { [id(1)]: { username: 'anna', display_name: 'Человек 1' } },
  items: [
    {
      usage_id: 1,
      occurred_at: at(20),
      model: 'rox-r1-max',
      input_tokens: 48_200,
      output_tokens: 3100,
      cost_usd: 0.412,
      account_id: id(1),
    },
    {
      usage_id: 2,
      occurred_at: at(45),
      model: 'model-without-a-price',
      input_tokens: 900,
      output_tokens: 0,
      cost_usd: null,
      account_id: null,
    },
  ],
};

const NOBODY = { account_id: null, username: null, display_name: null };
const personSpend = {
  kind: 'person',
  account_id: id(1),
  username: 'anna',
  display_name: 'Человек 1',
  people: 1,
  calls: 2,
  input_tokens: 150,
  output_tokens: 15,
  cost_usd: 1.25 as number | null,
  browser_usd: 0.25,
  own_key_usd: 0,
  unpriced_calls: 1,
};
const peopleSpend = {
  read_at: at(1),
  items: [
    personSpend,
    { ...personSpend, ...NOBODY, kind: 'rest', people: 7, cost_usd: 3 },
    {
      ...personSpend,
      ...NOBODY,
      kind: 'unlinked',
      people: 0,
      cost_usd: null,
      browser_usd: 0,
    },
  ],
};

const teams = {
  next_offset: null,
  teams: [
    {
      team_id: id(50),
      name: 'Мастерская',
      archived: false,
      member_count: 24,
      version: 3,
      owner_account_id: id(1),
    },
  ],
};
const team = {
  team_id: id(50),
  name: 'Мастерская',
  version: 3,
  archived: false,
  owner_account_id: id(1),
  owner_conflict: false,
  membership_conflict: false,
  people: {
    [id(1)]: { username: 'anna', display_name: 'Человек 1' },
    [id(2)]: { username: 'boris', display_name: null },
  },
  members: [
    { account_id: id(1), role: 'owner', active: true, crm_access: true },
    { account_id: id(2), role: 'member', active: true, crm_access: false },
  ],
  invites: [
    {
      invite_id: id(300),
      role: 'member',
      created_at: at(400),
      delivery: 'sent',
    },
  ],
  applications: [],
  channels: [],
  published_channels: [],
  agents: [],
  orphaned_jobs: [],
  history: [],
  next_offset: null,
};

const event = (
  eventId: number,
  command: number | null,
  operation: string,
  phase: string,
  outcome: string,
  action: string,
  minutesAgo: number
) => ({
  event_id: eventId,
  request_id: id(500 + eventId),
  command_id: command === null ? null : id(command),
  actor_account_id: id(1),
  operation,
  phase,
  outcome,
  action,
  target_id: command === null ? null : id(2),
  reason: command === null ? null : 'entitlement_change',
  occurred_at: at(minutesAgo),
});
const journal = {
  next_before: null,
  events: [
    event(5, null, 'read', 'result', 'allowed', 'overview', 4),
    event(4, 400, 'execute', 'result', 'applied', 'directory', 9),
    event(3, 400, 'execute', 'attempt', 'started', 'directory', 9),
    event(2, 400, 'preview', 'result', 'allowed', 'directory', 10),
    event(1, 400, 'preview', 'attempt', 'started', 'directory', 10),
  ],
};

const RULE = {
  id: 'free-day',
  level: 'plan',
  subject: 'free',
  priority: 10,
  mandatory: false,
  limits: [{ scope: 'channel', period: 'day', metric: 'requests', value: 100 }],
};
const BLOCK = {
  id: 'no-images',
  level: 'base',
  subject: '*',
  access: 'deny',
  limits: [],
};
const live = { time_zone: 'UTC', rules: [RULE, BLOCK] };
const oldRules = {
  time_zone: 'UTC',
  rules: [{ ...RULE, limits: [{ ...RULE.limits[0], value: 0 }] }],
};
const policy = (version: unknown) => ({
  version: version ?? 2,
  current_version: 2,
  revision: 5,
  live: version === 1 ? oldRules : live,
  draft: null,
  comparison: null,
  history: [
    { version: 2, published_at: at(600), rollback_of: null },
    { version: 1, published_at: at(9000), rollback_of: null },
  ],
});

const capacity = {
  raw_cap: 100,
  effective_cap: 90,
  allocated: 60,
  overcommit_pct: 67,
  overcommit_state: 'guaranteed',
};
const pool = {
  pool_id: 'pool_main',
  name: 'Основной пул',
  pool_kind: 'subscription',
  unit: 'usd',
  window_kind: '5h',
  target_overcommit_pct: 140,
  safe_buffer_pct: 10,
  fallback_pool_id: null,
  enabled: true,
  capacity,
};
const supply = {
  telemetry_state: 'unavailable',
  free_fallback_pool_id: null,
  total_fallback_requests_24h: 0,
  pools: [
    {
      ...pool,
      pool_role: 'primary',
      telemetry_live: false,
      routing_strategy: 'least_used',
      fallback_on_user_quota: false,
      fallback_on_pool_exhausted: false,
      fallback_on_429: false,
      healthy_sources: 1,
      assigned_accounts: 3,
      fallback_requests_24h: 0,
      capacity: { ...capacity, used: 0, remaining: 0 },
      sources: [
        {
          source_id: id(701),
          pool_id: 'pool_main',
          provider: 'claude_max',
          source_kind: 'subscription',
          route_provider: null,
          telemetry_live: false,
          display_name: 'Подписка 1',
          secret_hint: null,
          models: ['model-a'],
          hard_cap_amount: 100,
          used_in_window: 0,
          max_concurrency: 2,
          priority: 100,
          status: 'healthy',
        },
      ],
    },
  ],
};
const limitOf = (tail: number, handle: string, rest: object) => ({
  account_id: id(tail),
  status: 'active',
  handle,
  plan_tier: 'premium',
  allocations: [
    {
      pool_id: 'pool_main',
      mode: 'inherit_preset',
      has_override_row: false,
      limit_amount: 0,
      effective_source: 'none',
      effective_limit: null,
      active_boost: 0,
      total_limit: null,
      ai_paused: false,
      ...rest,
    },
  ],
});
const allocations = {
  pools: [pool],
  usage_state: 'unavailable',
  next_after: null,
  presets: [],
  accounts: [
    limitOf(1, 'anna', { effective_mode: 'blocked', effective_limit: 0 }),
    limitOf(2, 'boris', {
      effective_mode: 'pooled_cap',
      effective_source: 'preset',
      effective_limit: 45,
      total_limit: 45,
    }),
    limitOf(3, 'vera', {
      mode: 'pooled_cap',
      has_override_row: true,
      effective_mode: 'pooled_cap',
      effective_source: 'override',
      effective_limit: 0,
      total_limit: 0,
    }),
  ],
};

const TB = 1_000_000_000_000;
const plan = (
  tier: string,
  sale: string,
  prices: [number, number | null],
  routines: number,
  ai: number,
  people: object | null,
  terms: object = {}
) => ({
  tier,
  sale,
  built_in: {
    monthly_price_cents: prices[0],
    annual_price_per_month_cents: prices[1],
    max_active_routines: routines,
    storage_quota_bytes: TB,
    included_ai_cents: ai,
  },
  terms: { revision: 1, sale_closed: false, ...terms },
  changed_at: null,
  people,
});
const plans = {
  generated_at: at(0),
  storage_max_bytes: 100 * TB,
  people_unknown: null,
  plans: [
    plan('free', 'free', [0, null], 10, 100, { total: 96, assigned: 0 }),
    plan('premium', 'open', [4000, null], 1000, 2000, null),
    {
      ...plan(
        'business',
        'price_not_charged_yet',
        [9000, 8000],
        3000,
        6000,
        { total: 9, assigned: 6 },
        {
          revision: 3,
          description: 'Для команд, которым нужен общий счёт и поддержка.',
          benefits: ['Всё из Pro', 'Единый счёт на команду'],
          monthly_price_cents: 9900,
          storage_quota_bytes: 2 * TB,
        }
      ),
      changed_at: at(600),
    },
    plan(
      'max',
      'closed',
      [22_000, 20_000],
      10_000,
      20_000,
      { total: 0, assigned: 0 },
      { revision: 2, sale_closed: true }
    ),
  ],
};

const untouched = { revision: 1, changed_at: null };
const defaults = {
  areas: {
    spaces: {
      revision: 2,
      changed_at: '2026-12-27T18:00:00Z',
      value: { hidden: ['calls'] },
    },
    plugins: { ...untouched, value: {} },
    themes: { ...untouched, value: {} },
    models: { ...untouched, value: {} },
    skills: { ...untouched, value: {} },
    home: { ...untouched, value: { widgets: null } },
  },
  skills: [
    {
      id: id(71),
      slug: 'summary',
      title: 'Краткое содержание',
      description: 'Сжимает длинный текст',
      source: 'built_in',
      chose_on: 4,
      chose_off: 2,
    },
  ],
  plugins: null,
  generated_at: '2026-12-27T21:00:00Z',
};

const botsSpend = { cost_usd: 7.25, calls: 40, unpriced_calls: 3 };

const admins = {
  bootstrap_email: 'owner@example.org',
  active_owner_count: 1,
  admins: [
    {
      admin_id: '1',
      granted_at: '2026-12-01T10:00:00Z',
      email: 'owner@example.org',
      role: 'owner',
      active: true,
      note: '',
    },
    {
      admin_id: '2',
      granted_at: '2026-12-01T10:00:00Z',
      email: 'a.long.operator.address@example.org',
      role: 'admin',
      active: true,
      note: 'Оператор биллинга и команд',
    },
  ],
};

const overviews: Record<string, unknown> = {
  bots_spend: botsSpend,
  people_spend: peopleSpend,
};

export function answer(
  domain: string,
  query: Record<string, unknown>
): unknown {
  if (domain === 'overview') return overviews[String(query.view)] ?? overview;
  if (domain === 'services') return services;
  if (domain === 'supply') return supply;
  if (domain === 'plans') return plans;
  if (domain === 'defaults') return defaults;
  if (domain === 'policy') return policy(query.version);
  if (domain === 'allocations')
    return query.view === 'presets' ? { presets: [] } : allocations;
  if (domain === 'audit') return journal;
  if (domain === 'membership') return query.team_id ? team : teams;
  if (domain === 'directory' && query.view === 'accounts') return accounts;
  if (domain === 'directory' && query.view === 'activity') return activity;
  if (domain === 'admins') return admins;
  if (domain === 'directory' && query.view === 'usage') return spend;
  return { items: [], teams: [], next_offset: null };
}
