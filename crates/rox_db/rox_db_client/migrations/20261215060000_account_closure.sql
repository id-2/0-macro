SET LOCAL lock_timeout = '3s';

-- Account closure is recorded before any access is revoked or erased. The
-- access generation moves whenever an account closes or is restored, so tokens
-- minted before the change stop passing authorization even if unexpired.
ALTER TABLE accounts
    ADD COLUMN IF NOT EXISTS access_generation BIGINT NOT NULL DEFAULT 0
    CHECK (access_generation >= 0);

CREATE TABLE IF NOT EXISTS account_closure (
    account_id UUID PRIMARY KEY REFERENCES accounts(id) ON DELETE RESTRICT,
    state TEXT NOT NULL CHECK (state IN ('closed', 'restored', 'erased')),
    generation BIGINT NOT NULL CHECK (generation >= 1),
    reason TEXT NOT NULL,
    actor_account_id UUID,
    closed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    restore_deadline TIMESTAMPTZ NOT NULL,
    restored_at TIMESTAMPTZ,
    erased_at TIMESTAMPTZ,
    erasure_blocked_reason TEXT,
    erasure_review_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS account_closure_due_erasure
    ON account_closure (restore_deadline, account_id)
    WHERE state = 'closed';

CREATE TABLE IF NOT EXISTS account_erasure_receipt (
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    generation BIGINT NOT NULL CHECK (generation >= 1),
    service TEXT NOT NULL,
    outcome TEXT NOT NULL CHECK (outcome IN ('erased', 'retained', 'failed')),
    detail TEXT,
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (account_id, generation, service)
);

CREATE TABLE IF NOT EXISTS account_lifecycle_audit (
    id UUID PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    generation BIGINT NOT NULL,
    action TEXT NOT NULL CHECK (
        action IN ('closed', 'restored', 'erased', 'erasure_blocked', 'restore_denied')
    ),
    actor_account_id UUID,
    detail TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS account_lifecycle_audit_account
    ON account_lifecycle_audit (account_id, created_at);
