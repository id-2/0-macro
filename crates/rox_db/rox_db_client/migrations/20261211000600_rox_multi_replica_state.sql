-- RX-14 M-4: Multi-replica PostgreSQL state tables for registration sessions,
-- Team v2 invite exchange intents, and authenticated @rox.one inbound deliveries.
-- Strictly additive migration.

CREATE TABLE IF NOT EXISTS rox_registration_sessions (
    token_hash BYTEA PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    email TEXT NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_rox_registration_sessions_account_active
    ON rox_registration_sessions (account_id)
    WHERE consumed_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_rox_registration_sessions_expires
    ON rox_registration_sessions (expires_at)
    WHERE consumed_at IS NULL;

CREATE TABLE IF NOT EXISTS team_invite_intents (
    intent_id UUID PRIMARY KEY,
    invite_id UUID NOT NULL REFERENCES team_invite_links_v2(id) ON DELETE CASCADE,
    team_id UUID NOT NULL,
    token_hash BYTEA NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'consumed', 'expired', 'revoked')),
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_by_account_id UUID REFERENCES accounts(id) ON DELETE SET NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_team_invite_intents_pending
    ON team_invite_intents (invite_id, expires_at)
    WHERE status = 'pending';

CREATE TABLE IF NOT EXISTS rox_inbound_deliveries (
    id UUID PRIMARY KEY,
    recipient_handle TEXT NOT NULL,
    mailbox_account_id UUID REFERENCES accounts(id) ON DELETE SET NULL,
    message_id TEXT NOT NULL,
    from_address TEXT NOT NULL,
    subject TEXT NOT NULL,
    text_body TEXT,
    sanitized_html_body TEXT,
    spam_score DOUBLE PRECISION,
    received_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (recipient_handle, message_id)
);

CREATE INDEX IF NOT EXISTS idx_rox_inbound_deliveries_account_received
    ON rox_inbound_deliveries (mailbox_account_id, received_at DESC)
    WHERE mailbox_account_id IS NOT NULL;
