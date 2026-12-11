-- RX-01: Immutable account identity and managed staff role registry.
-- Strictly additive migration: preserves all existing macro_user and User tables/columns.

CREATE TABLE IF NOT EXISTS accounts (
    id UUID PRIMARY KEY,
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'active', 'suspended', 'closed')),
    plan_tier TEXT NOT NULL DEFAULT 'rox_pilot',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    activated_at TIMESTAMPTZ
);

CREATE TABLE IF NOT EXISTS account_user_links (
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    macro_user_id UUID UNIQUE,
    user_profile_id TEXT UNIQUE,
    is_primary BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (account_id, user_profile_id)
);

CREATE INDEX IF NOT EXISTS idx_account_user_links_account_id
    ON account_user_links (account_id);

CREATE UNIQUE INDEX IF NOT EXISTS idx_account_user_links_primary
    ON account_user_links (account_id)
    WHERE is_primary = TRUE;

CREATE TABLE IF NOT EXISTS staff_roles (
    account_id UUID PRIMARY KEY REFERENCES accounts(id) ON DELETE RESTRICT,
    role TEXT NOT NULL,
    granted_by TEXT,
    granted_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    revoked_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_staff_roles_active
    ON staff_roles (account_id)
    WHERE revoked_at IS NULL;
