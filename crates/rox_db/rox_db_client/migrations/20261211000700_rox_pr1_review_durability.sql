-- PR #1 review hardening: durable cross-replica registration tokens,
-- session-bound passkey step-up freshness, and durable S3-over-Drive pointers.
-- Strictly additive migration.

ALTER TABLE rox_registration_sessions
    ADD COLUMN IF NOT EXISTS held_access_token_enc BYTEA,
    ADD COLUMN IF NOT EXISTS held_refresh_token_enc BYTEA;

CREATE TABLE IF NOT EXISTS rox_session_stepups (
    session_fingerprint BYTEA PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    verified_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_rox_session_stepups_account_expires
    ON rox_session_stepups (account_id, expires_at DESC);

CREATE TABLE IF NOT EXISTS rox_drive_s3_pointers (
    bucket TEXT NOT NULL,
    object_key TEXT NOT NULL,
    object_id UUID NOT NULL,
    version_id UUID NOT NULL,
    owner_kind TEXT NOT NULL,
    owner_id UUID NOT NULL,
    size_bytes BIGINT NOT NULL,
    content_type TEXT NOT NULL,
    etag TEXT NOT NULL,
    plaintext_sha256 TEXT NOT NULL,
    ciphertext_sha256 TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (bucket, object_key)
);

CREATE INDEX IF NOT EXISTS idx_rox_drive_s3_pointers_bucket_key
    ON rox_drive_s3_pointers (bucket, object_key);
