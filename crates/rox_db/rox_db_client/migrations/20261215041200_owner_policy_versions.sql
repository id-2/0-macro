SET LOCAL lock_timeout = '3s';

-- The singleton serializes compare-and-publish, including the first draft.
-- A revision changes on every edit; a version changes only on publication.
CREATE TABLE owner_policy_head (
    singleton BOOLEAN PRIMARY KEY DEFAULT true CHECK (singleton),
    revision BIGINT NOT NULL DEFAULT 0 CHECK (revision >= 0),
    version BIGINT NOT NULL DEFAULT 0 CHECK (version BETWEEN 0 AND revision),
    draft JSONB CHECK (jsonb_typeof(draft) = 'object'),
    command_id UUID,
    actor_account_id UUID
);
INSERT INTO owner_policy_head DEFAULT VALUES;

-- Snapshots are append-only. A release ends at the next published_at, not
-- when its last window closes. A rollback gets its own version and timestamp.
CREATE TABLE owner_policy_versions (
    version BIGINT PRIMARY KEY CHECK (version > 0),
    revision BIGINT UNIQUE NOT NULL CHECK (revision >= version),
    published_at TIMESTAMPTZ NOT NULL,
    policy JSONB NOT NULL CHECK (jsonb_typeof(policy) = 'object'),
    rollback_of BIGINT REFERENCES owner_policy_versions(version) CHECK (rollback_of < version),
    command_id UUID UNIQUE NOT NULL,
    actor_account_id UUID NOT NULL
);

-- Desired changes only; delivery and Core acknowledgement are separate facts.
CREATE TABLE owner_policy_targets (
    version BIGINT NOT NULL REFERENCES owner_policy_versions(version),
    account_id UUID NOT NULL,
    channel TEXT NOT NULL CHECK (channel IN ('internal', 'external')),
    PRIMARY KEY (version, account_id, channel)
);
CREATE INDEX owner_policy_targets_account ON owner_policy_targets(account_id, channel, version DESC);
