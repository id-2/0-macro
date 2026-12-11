-- RX-04: Transactional domain outbox and idempotent resource provisioning operations.
-- Strictly additive migration.

CREATE TABLE IF NOT EXISTS domain_outbox (
    id UUID PRIMARY KEY,
    event_type TEXT NOT NULL,
    event_version INT NOT NULL,
    aggregate_id UUID NOT NULL,
    payload JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    published_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_domain_outbox_unpublished
    ON domain_outbox (created_at)
    WHERE published_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_domain_outbox_aggregate
    ON domain_outbox (aggregate_id, event_type);

CREATE TABLE IF NOT EXISTS provisioning_operations (
    id UUID PRIMARY KEY,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('account', 'team')),
    owner_id UUID NOT NULL,
    resource_kind TEXT NOT NULL,
    slot TEXT NOT NULL,
    operation_id UUID NOT NULL UNIQUE,
    state TEXT NOT NULL
        CHECK (state IN ('pending', 'processing', 'ready', 'retryable', 'unknown', 'blocked', 'revoked')),
    external_id TEXT,
    attempts INT NOT NULL DEFAULT 0,
    lease_until TIMESTAMPTZ,
    next_retry_at TIMESTAMPTZ,
    error_code TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (owner_kind, owner_id, resource_kind, slot)
);

CREATE INDEX IF NOT EXISTS idx_provisioning_operations_due
    ON provisioning_operations (state, next_retry_at)
    WHERE state IN ('pending', 'retryable');

CREATE INDEX IF NOT EXISTS idx_provisioning_operations_owner
    ON provisioning_operations (owner_kind, owner_id);
