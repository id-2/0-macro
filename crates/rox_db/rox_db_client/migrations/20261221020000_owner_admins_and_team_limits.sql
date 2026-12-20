-- Multi-admin platform access (seeded with hi@rox.one as primary owner)
-- and federated per-team limits across all Rox apps, APIs, storage, and automations.

CREATE TABLE IF NOT EXISTS owner_platform_admins (
    admin_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email TEXT NOT NULL,
    account_id UUID REFERENCES accounts(id) ON DELETE SET NULL,
    role TEXT NOT NULL DEFAULT 'admin' CHECK (role IN ('owner', 'admin')),
    note TEXT NOT NULL DEFAULT '',
    granted_by_account_id UUID,
    granted_by_command_id UUID,
    granted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at TIMESTAMPTZ,
    revoked_by_command_id UUID
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_owner_platform_admins_email_lower
    ON owner_platform_admins (lower(email));

INSERT INTO owner_platform_admins (email, role, note)
VALUES ('hi@rox.one', 'owner', 'Primary platform owner (bootstrap)')
ON CONFLICT ((lower(email))) DO NOTHING;

CREATE TABLE IF NOT EXISTS owner_team_limits (
    team_id UUID PRIMARY KEY,
    max_members INTEGER CHECK (max_members IS NULL OR max_members >= 1),
    ai_budget_usd_month DOUBLE PRECISION
        CHECK (ai_budget_usd_month IS NULL OR ai_budget_usd_month >= 0),
    ai_ru_limit_window DOUBLE PRECISION
        CHECK (ai_ru_limit_window IS NULL OR ai_ru_limit_window >= 0),
    storage_quota_gb INTEGER CHECK (storage_quota_gb IS NULL OR storage_quota_gb >= 1),
    max_active_routines INTEGER
        CHECK (max_active_routines IS NULL OR max_active_routines >= 0),
    max_custom_agents INTEGER
        CHECK (max_custom_agents IS NULL OR max_custom_agents >= 0),
    max_mailboxes INTEGER CHECK (max_mailboxes IS NULL OR max_mailboxes >= 0),
    max_api_keys INTEGER CHECK (max_api_keys IS NULL OR max_api_keys >= 0),
    enabled_apps JSONB NOT NULL DEFAULT '["mail","calendar","passwords","contacts","chats","agents","storage","crm","tasks","automations","skills","calls","kb","extensions"]'::jsonb,
    fallback_to_free_pool BOOLEAN NOT NULL DEFAULT true,
    updated_by_command_id UUID,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
