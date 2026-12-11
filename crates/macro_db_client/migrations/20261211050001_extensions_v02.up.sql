-- Rox extensions v0.2 core migration (placeholder number; lead assigns real timestamp).
-- 1. Partial index on `agent_session_source(acting_session_id)` for session lineage & child cost (B09, B18, D08, D09, D10).
-- 2. Isolated `extension_curator_draft_queue` table for D16 external verified index proposals (structurally Draft-only, never installable).
-- 3. Opaque metadata table `extension_secret_bindings` for `secrets.use` (NEVER stores raw secret bytes).

SET LOCAL lock_timeout = '5s';

CREATE INDEX IF NOT EXISTS agent_session_source_acting_session_id_idx
    ON agent_session_source (acting_session_id)
    WHERE acting_session_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS extension_curator_draft_queue (
    draft_id          UUID PRIMARY KEY,
    source_catalog_id TEXT NOT NULL,
    source_url        TEXT NOT NULL CHECK (source_url LIKE 'https://%'),
    source_sequence   BIGINT NOT NULL CHECK (source_sequence >= 1),
    index_sha256      TEXT NOT NULL,
    package_id        TEXT NOT NULL,
    version           TEXT NOT NULL,
    content_hash      TEXT NOT NULL,
    permissions       JSONB NOT NULL DEFAULT '[]'::jsonb,
    state             TEXT NOT NULL DEFAULT 'draft' CHECK (state IN ('draft', 'dismissed')),
    installable       BOOLEAN NOT NULL DEFAULT FALSE CHECK (installable = FALSE),
    proposed_by       TEXT NOT NULL,
    proposed_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    dismiss_reason    TEXT
);

CREATE INDEX IF NOT EXISTS extension_curator_draft_queue_state_idx
    ON extension_curator_draft_queue (state, proposed_at DESC);

CREATE UNIQUE INDEX IF NOT EXISTS extension_curator_draft_queue_dedup_idx
    ON extension_curator_draft_queue (source_catalog_id, package_id, version, content_hash)
    WHERE state = 'draft';

-- Opaque secret reference metadata ONLY. Raw credential bytes live exclusively in the host
-- KMS/vault store and are NEVER stored in Postgres tables read by extensions.
CREATE TABLE IF NOT EXISTS extension_secret_bindings (
    secret_ref        TEXT PRIMARY KEY,
    owner_user_id     TEXT NOT NULL,
    profile_id        UUID NOT NULL,
    provider_hint     TEXT NOT NULL,
    allowed_hosts     JSONB NOT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    revoked_at        TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS extension_secret_bindings_profile_idx
    ON extension_secret_bindings (profile_id)
    WHERE revoked_at IS NULL;
