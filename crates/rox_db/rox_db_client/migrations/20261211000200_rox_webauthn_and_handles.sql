-- RX-02 & RX-03: Persistent WebAuthn credentials/challenges and unified handle registry.
-- Strictly additive migration.

CREATE TABLE IF NOT EXISTS webauthn_credentials (
    id UUID PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    credential_id BYTEA UNIQUE NOT NULL,
    public_key_cose BYTEA NOT NULL,
    sign_count BIGINT NOT NULL DEFAULT 0,
    backup_eligible BOOLEAN NOT NULL DEFAULT FALSE,
    backup_state BOOLEAN NOT NULL DEFAULT FALSE,
    transports TEXT[] NOT NULL DEFAULT '{}',
    label TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_used_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_webauthn_credentials_account_active
    ON webauthn_credentials (account_id)
    WHERE revoked_at IS NULL;

CREATE TABLE IF NOT EXISTS webauthn_challenges (
    id UUID PRIMARY KEY,
    attempt_id UUID NOT NULL,
    account_id UUID REFERENCES accounts(id) ON DELETE RESTRICT,
    email TEXT NOT NULL,
    ceremony TEXT NOT NULL CHECK (ceremony IN ('register', 'assert', 'recovery')),
    challenge_b64 TEXT NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_webauthn_challenges_attempt
    ON webauthn_challenges (attempt_id, ceremony)
    WHERE consumed_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_webauthn_challenges_expires
    ON webauthn_challenges (expires_at)
    WHERE consumed_at IS NULL;

CREATE TABLE IF NOT EXISTS handles (
    normalized TEXT PRIMARY KEY,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('account', 'team', 'reserved')),
    account_id UUID REFERENCES accounts(id) ON DELETE RESTRICT,
    team_id UUID,
    reservation_id UUID,
    state TEXT NOT NULL CHECK (state IN ('reserved', 'active', 'retired', 'system_reserved')),
    expires_at TIMESTAMPTZ,
    version BIGINT NOT NULL DEFAULT 1,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (
        state <> 'active'
        OR ((account_id IS NOT NULL)::INT + (team_id IS NOT NULL)::INT) = 1
    ),
    CHECK (
        state <> 'active'
        OR (owner_kind = 'account' AND account_id IS NOT NULL AND team_id IS NULL)
        OR (owner_kind = 'team' AND team_id IS NOT NULL AND account_id IS NULL)
    )
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_handles_active_account
    ON handles (account_id)
    WHERE state = 'active' AND account_id IS NOT NULL;

CREATE UNIQUE INDEX IF NOT EXISTS idx_handles_active_team
    ON handles (team_id)
    WHERE state = 'active' AND team_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_handles_reserved_expires
    ON handles (expires_at)
    WHERE state = 'reserved';
