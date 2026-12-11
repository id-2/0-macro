-- RX-09 & RX-10: Storage quota engine (personal 1 TB + team 10 GB base + consented unused capacity),
-- reservation ledger, multi-provider object registry (S3 / Google Drive) and physical pool accounting.
-- Strictly additive migration.

CREATE TABLE IF NOT EXISTS storage_accounts (
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('account', 'team')),
    owner_id UUID NOT NULL,
    quota_bytes BIGINT NOT NULL CHECK (quota_bytes >= 0),
    used_bytes BIGINT NOT NULL DEFAULT 0 CHECK (used_bytes >= 0),
    reserved_bytes BIGINT NOT NULL DEFAULT 0 CHECK (reserved_bytes >= 0),
    deficit_bytes BIGINT NOT NULL DEFAULT 0 CHECK (deficit_bytes >= 0),
    version BIGINT NOT NULL DEFAULT 1,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (owner_kind, owner_id)
);

CREATE TABLE IF NOT EXISTS team_storage_contributions (
    account_id UUID PRIMARY KEY REFERENCES accounts(id) ON DELETE RESTRICT,
    team_id UUID NOT NULL,
    consented_cap_bytes BIGINT NOT NULL DEFAULT 0 CHECK (consented_cap_bytes >= 0),
    allocated_bytes BIGINT NOT NULL DEFAULT 0 CHECK (allocated_bytes >= 0),
    version BIGINT NOT NULL DEFAULT 1,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (allocated_bytes <= consented_cap_bytes)
);

CREATE INDEX IF NOT EXISTS idx_team_storage_contributions_team
    ON team_storage_contributions (team_id, account_id);

CREATE TABLE IF NOT EXISTS storage_reservations (
    upload_id UUID PRIMARY KEY,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('account', 'team')),
    owner_id UUID NOT NULL,
    reserved_bytes BIGINT NOT NULL CHECK (reserved_bytes >= 0),
    actual_bytes BIGINT CHECK (actual_bytes IS NULL OR actual_bytes >= 0),
    state TEXT NOT NULL CHECK (state IN ('reserved', 'committed', 'released', 'expired')),
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_storage_reservations_owner_active
    ON storage_reservations (owner_kind, owner_id)
    WHERE state = 'reserved';

CREATE INDEX IF NOT EXISTS idx_storage_reservations_expires
    ON storage_reservations (expires_at)
    WHERE state = 'reserved';

CREATE TABLE IF NOT EXISTS storage_object_providers (
    object_id TEXT NOT NULL,
    version_id TEXT NOT NULL,
    provider TEXT NOT NULL CHECK (provider IN ('s3', 'google_drive')),
    external_file_id TEXT,
    parent_folder_id TEXT,
    plaintext_sha256 TEXT NOT NULL,
    ciphertext_sha256 TEXT,
    key_id TEXT,
    size_bytes BIGINT NOT NULL CHECK (size_bytes >= 0),
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('account', 'team')),
    owner_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (object_id, version_id)
);

CREATE INDEX IF NOT EXISTS idx_storage_object_providers_owner
    ON storage_object_providers (owner_kind, owner_id, provider);

CREATE TABLE IF NOT EXISTS physical_pool_state (
    pool_id TEXT PRIMARY KEY,
    expected_owner_permission_id TEXT,
    limit_bytes BIGINT CHECK (limit_bytes IS NULL OR limit_bytes >= 0),
    usage_bytes BIGINT CHECK (usage_bytes IS NULL OR usage_bytes >= 0),
    safety_margin_bytes BIGINT NOT NULL DEFAULT 0 CHECK (safety_margin_bytes >= 0),
    reserved_bytes BIGINT NOT NULL DEFAULT 0 CHECK (reserved_bytes >= 0),
    observed_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
