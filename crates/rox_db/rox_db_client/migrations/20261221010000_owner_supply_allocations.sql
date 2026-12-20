-- Owner supply pools (subscriptions, API keys with hard caps, dedicated free-model fallback pool),
-- pooled overcommit allocations, temporary quota boosts, and allocation presets.

CREATE TABLE IF NOT EXISTS owner_capacity_pools (
    pool_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    pool_role TEXT NOT NULL CHECK (pool_role IN ('primary', 'fallback_free')),
    pool_kind TEXT NOT NULL CHECK (pool_kind IN ('subscription', 'api_key', 'free_upstream')),
    unit TEXT NOT NULL CHECK (unit IN ('ru', 'usd', 'rpm')),
    window_kind TEXT NOT NULL CHECK (window_kind IN ('5h', '24h', '7d', '30d', 'unlimited')),
    routing_strategy TEXT NOT NULL DEFAULT 'least_used'
        CHECK (routing_strategy IN ('least_used', 'fill_first', 'priority_order', 'round_robin')),
    target_overcommit_pct INTEGER NOT NULL DEFAULT 140
        CHECK (target_overcommit_pct BETWEEN 100 AND 500),
    safe_buffer_pct INTEGER NOT NULL DEFAULT 10
        CHECK (safe_buffer_pct BETWEEN 0 AND 50),
    fallback_pool_id TEXT REFERENCES owner_capacity_pools(pool_id) ON DELETE SET NULL,
    fallback_on_user_quota BOOLEAN NOT NULL DEFAULT true,
    fallback_on_pool_exhausted BOOLEAN NOT NULL DEFAULT true,
    fallback_on_429 BOOLEAN NOT NULL DEFAULT true,
    soft_rpm_per_user INTEGER CHECK (soft_rpm_per_user IS NULL OR soft_rpm_per_user > 0),
    enabled BOOLEAN NOT NULL DEFAULT true,
    updated_by_command_id UUID,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS owner_upstream_sources (
    source_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    pool_id TEXT NOT NULL REFERENCES owner_capacity_pools(pool_id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK (provider IN (
        'openai_api',
        'anthropic_api',
        'gemini_api',
        'google_ultra',
        'chatgpt_pro_200',
        'claude_max',
        'opencode_go',
        'openrouter_free',
        'gemini_free',
        'custom_openai'
    )),
    source_kind TEXT NOT NULL CHECK (source_kind IN ('api_key', 'subscription', 'free_upstream')),
    display_name TEXT NOT NULL,
    -- Masked hint only (e.g. 'sk-ant-...9f2a' or 'oauth:main'). Plaintext secrets are never stored here.
    secret_hint TEXT NOT NULL,
    secret_digest_sha256 TEXT,
    models_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    hard_cap_amount DOUBLE PRECISION NOT NULL DEFAULT 0 CHECK (hard_cap_amount >= 0),
    observed_cap_amount DOUBLE PRECISION
        CHECK (observed_cap_amount IS NULL OR observed_cap_amount >= 0),
    used_in_window DOUBLE PRECISION NOT NULL DEFAULT 0 CHECK (used_in_window >= 0),
    hard_cap_rpm INTEGER CHECK (hard_cap_rpm IS NULL OR hard_cap_rpm > 0),
    max_concurrency INTEGER NOT NULL DEFAULT 2 CHECK (max_concurrency BETWEEN 1 AND 200),
    priority INTEGER NOT NULL DEFAULT 100,
    status TEXT NOT NULL DEFAULT 'healthy'
        CHECK (status IN ('healthy', 'degraded', 'cooldown', 'exhausted', 'auth_expired', 'paused')),
    cooldown_until TIMESTAMPTZ,
    last_429_at TIMESTAMPTZ,
    window_reset_at TIMESTAMPTZ,
    updated_by_command_id UUID,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_owner_upstream_sources_pool_priority
    ON owner_upstream_sources (pool_id, priority ASC, created_at ASC);

CREATE TABLE IF NOT EXISTS owner_pool_allocation_presets (
    tier TEXT NOT NULL,
    pool_id TEXT NOT NULL REFERENCES owner_capacity_pools(pool_id) ON DELETE CASCADE,
    limit_amount DOUBLE PRECISION NOT NULL DEFAULT 0 CHECK (limit_amount >= 0),
    allow_free_fallback BOOLEAN NOT NULL DEFAULT true,
    updated_by_command_id UUID,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (tier, pool_id)
);

CREATE TABLE IF NOT EXISTS owner_account_pool_allocations (
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    pool_id TEXT NOT NULL REFERENCES owner_capacity_pools(pool_id) ON DELETE CASCADE,
    mode TEXT NOT NULL DEFAULT 'pooled_cap'
        CHECK (mode IN ('inherit_preset', 'pooled_cap', 'percent_of_pool', 'blocked')),
    limit_amount DOUBLE PRECISION NOT NULL DEFAULT 0 CHECK (limit_amount >= 0),
    share_pct DOUBLE PRECISION
        CHECK (share_pct IS NULL OR (share_pct >= 0 AND share_pct <= 100)),
    used_in_window DOUBLE PRECISION NOT NULL DEFAULT 0 CHECK (used_in_window >= 0),
    fallback_requests_24h INTEGER NOT NULL DEFAULT 0 CHECK (fallback_requests_24h >= 0),
    ai_paused BOOLEAN NOT NULL DEFAULT false,
    window_reset_at TIMESTAMPTZ,
    updated_by_command_id UUID,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (account_id, pool_id)
);

CREATE INDEX IF NOT EXISTS idx_owner_account_pool_allocations_pool
    ON owner_account_pool_allocations (pool_id, account_id);

CREATE TABLE IF NOT EXISTS owner_account_quota_boosts (
    boost_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    pool_id TEXT NOT NULL REFERENCES owner_capacity_pools(pool_id) ON DELETE CASCADE,
    extra_amount DOUBLE PRECISION NOT NULL CHECK (extra_amount > 0),
    expires_at TIMESTAMPTZ NOT NULL,
    reason TEXT NOT NULL DEFAULT '',
    command_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_owner_account_quota_boosts_active
    ON owner_account_quota_boosts (account_id, pool_id, expires_at DESC);

-- Seed canonical pools: dedicated free-model fallback pool first, then primary pools pointing to it.
INSERT INTO owner_capacity_pools (
    pool_id, name, pool_role, pool_kind, unit, window_kind,
    routing_strategy, target_overcommit_pct, safe_buffer_pct,
    fallback_pool_id, fallback_on_user_quota, fallback_on_pool_exhausted, fallback_on_429,
    soft_rpm_per_user, enabled
) VALUES (
    'pool_free_models', 'Бесплатные модели (Fallback)', 'fallback_free', 'free_upstream',
    'rpm', 'unlimited', 'priority_order', 100, 0,
    NULL, false, false, false, 12, true
) ON CONFLICT (pool_id) DO NOTHING;

INSERT INTO owner_capacity_pools (
    pool_id, name, pool_role, pool_kind, unit, window_kind,
    routing_strategy, target_overcommit_pct, safe_buffer_pct,
    fallback_pool_id, fallback_on_user_quota, fallback_on_pool_exhausted, fallback_on_429,
    soft_rpm_per_user, enabled
) VALUES
    ('pool_claude_max',   'Claude Max',                'primary', 'subscription', 'ru',  '5h',  'least_used',     140, 10, 'pool_free_models', true, true, true, NULL, true),
    ('pool_chatgpt_pro',  'ChatGPT Pro $200',          'primary', 'subscription', 'ru',  '5h',  'least_used',     145, 10, 'pool_free_models', true, true, true, NULL, true),
    ('pool_google_ultra', 'Google AI Ultra',           'primary', 'subscription', 'ru',  '24h', 'fill_first',     150, 10, 'pool_free_models', true, true, true, NULL, true),
    ('pool_opencode_go',  'OpenCode Go',               'primary', 'subscription', 'ru',  '24h', 'least_used',     140, 10, 'pool_free_models', true, true, true, NULL, true),
    ('pool_paid_api',     'API-ключи (Hard Cap USD)',  'primary', 'api_key',      'usd', '30d', 'priority_order', 100,  5, 'pool_free_models', true, true, true, NULL, true)
ON CONFLICT (pool_id) DO NOTHING;
