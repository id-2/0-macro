SET LOCAL lock_timeout = '3s';

-- The account lifecycle audit table is the single transition history. Extend it
-- with the activation/suspension actions and an operation id for idempotency
-- instead of creating a parallel ledger.
ALTER TABLE account_lifecycle_audit
    ADD COLUMN IF NOT EXISTS operation_id UUID,
    ADD COLUMN IF NOT EXISTS outcome TEXT NOT NULL DEFAULT 'applied';

ALTER TABLE account_lifecycle_audit
    DROP CONSTRAINT IF EXISTS account_lifecycle_audit_action_check;

ALTER TABLE account_lifecycle_audit
    ADD CONSTRAINT account_lifecycle_audit_action_check CHECK (
        action IN (
            'activated',
            'suspended',
            'resumed',
            'closed',
            'restored',
            'erased',
            'erasure_blocked',
            'restore_denied'
        )
    );

CREATE UNIQUE INDEX IF NOT EXISTS account_lifecycle_audit_operation
    ON account_lifecycle_audit (operation_id)
    WHERE operation_id IS NOT NULL;

-- One persisted contract per account. Lifecycle stage and access generation
-- remain authoritative on accounts; this row carries the monotonic contract
-- version that every read model and delivery worker keys off.
CREATE TABLE IF NOT EXISTS account_contracts (
    account_id UUID PRIMARY KEY REFERENCES accounts(id) ON DELETE RESTRICT,
    contract_version BIGINT NOT NULL DEFAULT 1 CHECK (contract_version >= 1),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Desired resources are contract inputs, separate from observed state.
CREATE TABLE IF NOT EXISTS account_desired_resources (
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    resource_kind TEXT NOT NULL CHECK (
        resource_kind IN (
            'mailbox',
            'calendar',
            'drive_folder',
            'quota',
            'inference_key',
            'application_key',
            'starter_content',
            'starter_channel'
        )
    ),
    slot TEXT NOT NULL CHECK (length(slot) BETWEEN 1 AND 64),
    required BOOLEAN NOT NULL,
    spec JSONB NOT NULL DEFAULT '{}'::jsonb CHECK (jsonb_typeof(spec) = 'object'),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (account_id, resource_kind, slot)
);

-- Append-only receipts from owning systems. The latest receipt by observed_at
-- confirms (or rejects) a resource; no surface may synthesize readiness.
CREATE TABLE IF NOT EXISTS account_resource_receipts (
    id UUID PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    resource_kind TEXT NOT NULL,
    slot TEXT NOT NULL,
    operation_id UUID NOT NULL,
    source TEXT NOT NULL CHECK (source ~ '^[a-z][a-z0-9_]{0,63}$'),
    state TEXT NOT NULL CHECK (
        state IN (
            'pending',
            'ready',
            'retrying',
            'blocked',
            'unknown',
            'revoked',
            'unconfigured'
        )
    ),
    reason TEXT,
    external_id TEXT,
    observed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (account_id, resource_kind, slot, operation_id, state)
);

CREATE INDEX IF NOT EXISTS account_resource_receipts_latest
    ON account_resource_receipts (account_id, resource_kind, slot, observed_at DESC, created_at DESC);

-- Agent accounts derive entitlement and resource scope from a linked payer.
CREATE TABLE IF NOT EXISTS account_payer_links (
    account_id UUID PRIMARY KEY REFERENCES accounts(id) ON DELETE RESTRICT,
    payer_account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    team_id UUID,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (account_id <> payer_account_id)
);

CREATE INDEX IF NOT EXISTS account_payer_links_payer
    ON account_payer_links (payer_account_id);

-- Persisted activation checkpoints shared by every entry path.
CREATE TABLE IF NOT EXISTS account_activation_checkpoints (
    account_id UUID PRIMARY KEY REFERENCES accounts(id) ON DELETE RESTRICT,
    state TEXT NOT NULL CHECK (state IN ('required', 'blocked', 'completed')),
    step TEXT NOT NULL CHECK (step IN ('passkey', 'handle', 'provisioning', 'complete')),
    reason TEXT,
    next_action TEXT,
    source TEXT NOT NULL DEFAULT 'activation_gate',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Resumable operator-visible backfill runs and findings.
CREATE TABLE IF NOT EXISTS account_state_backfill_runs (
    id UUID PRIMARY KEY,
    mode TEXT NOT NULL CHECK (mode IN ('dry_run', 'apply')),
    status TEXT NOT NULL CHECK (status IN ('running', 'completed', 'failed')),
    cursor TEXT,
    scanned_count BIGINT NOT NULL DEFAULT 0,
    linked_count BIGINT NOT NULL DEFAULT 0,
    created_account_count BIGINT NOT NULL DEFAULT 0,
    agent_account_count BIGINT NOT NULL DEFAULT 0,
    classified_count BIGINT NOT NULL DEFAULT 0,
    unresolved_count BIGINT NOT NULL DEFAULT 0,
    error TEXT,
    started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS account_state_backfill_runs_recent
    ON account_state_backfill_runs (started_at DESC);

CREATE TABLE IF NOT EXISTS account_state_backfill_findings (
    run_id UUID NOT NULL REFERENCES account_state_backfill_runs(id) ON DELETE CASCADE,
    seq BIGSERIAL NOT NULL,
    subject_kind TEXT NOT NULL CHECK (subject_kind IN ('profile', 'agent', 'account')),
    subject_id TEXT NOT NULL,
    finding TEXT NOT NULL,
    detail JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (run_id, seq)
);

CREATE INDEX IF NOT EXISTS account_state_backfill_findings_subject
    ON account_state_backfill_findings (subject_id);

-- Seed the contract for accounts that already exist. Missing observations stay
-- unknown at read time; no ready state is inferred here.
INSERT INTO account_contracts (account_id)
SELECT id FROM accounts
ON CONFLICT (account_id) DO NOTHING;

INSERT INTO account_desired_resources (account_id, resource_kind, slot, required, spec)
SELECT a.id, v.resource_kind, v.slot, v.required, v.spec
FROM accounts a
CROSS JOIN (
    VALUES
        ('mailbox', 'primary', TRUE, '{"suffix":"@rox.one"}'::jsonb),
        ('calendar', 'personal', TRUE, '{"scope":"personal"}'::jsonb),
        ('drive_folder', 'personal', TRUE, '{"scope":"personal"}'::jsonb),
        ('quota', 'personal', TRUE, '{"scope":"personal"}'::jsonb),
        ('inference_key', 'default', TRUE, '{"class":"internal","slot":"default"}'::jsonb),
        ('starter_content', 'default', FALSE, '{}'::jsonb)
) AS v(resource_kind, slot, required, spec)
ON CONFLICT (account_id, resource_kind, slot) DO NOTHING;
