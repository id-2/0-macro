-- Extensions platform: lifecycle core (profiles, installs, settings, snapshots, operations,
-- package data) and authority (team policy, consent, grants, revocations, leases, audit).
-- Merged by R2 from P3 (lifecycle) and P4 (authority). Placeholder file name: the lead creates
-- the real pair with `cargo sqlx migrate add -r extensions` (from crates/macro_db_client).
-- Owner of every query on these tables: crates/extensions (outbound/postgres.rs, outbound/authority_pg).

SET LOCAL lock_timeout = '5s';

-- A named set of installs owned by exactly one user or one team. An agent teammate is a user.
CREATE TABLE extension_profiles (
    id UUID PRIMARY KEY,
    user_id TEXT REFERENCES "User" (id) ON DELETE CASCADE,
    team_id UUID REFERENCES team (id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (name <> '' AND length(name) <= 120),
    -- The profile an owner gets without creating one. One live default per owner.
    is_default BOOLEAN NOT NULL DEFAULT FALSE,
    created_by TEXT REFERENCES "User" (id) ON DELETE SET NULL,
    -- Adds 1 on every committed operation; a plan records it and apply compares it.
    revision BIGINT NOT NULL DEFAULT 0 CHECK (revision >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ,
    CONSTRAINT extension_profiles_owner_check CHECK (
        (user_id IS NOT NULL)::int + (team_id IS NOT NULL)::int = 1
    )
);

CREATE INDEX extension_profiles_user ON extension_profiles (user_id) WHERE deleted_at IS NULL;
CREATE INDEX extension_profiles_team ON extension_profiles (team_id) WHERE deleted_at IS NULL;
CREATE UNIQUE INDEX extension_profiles_user_default
    ON extension_profiles (user_id) WHERE is_default AND deleted_at IS NULL AND user_id IS NOT NULL;
CREATE UNIQUE INDEX extension_profiles_team_default
    ON extension_profiles (team_id) WHERE is_default AND deleted_at IS NULL AND team_id IS NOT NULL;

-- The personal profile every session of a user runs. A server row, so it holds on every client.
CREATE TABLE extension_profile_selections (
    user_id TEXT PRIMARY KEY REFERENCES "User" (id) ON DELETE CASCADE,
    profile_id UUID NOT NULL REFERENCES extension_profiles (id) ON DELETE CASCADE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Deleting a profile cascades through this column; the primary key does not lead with it.
CREATE INDEX extension_profile_selections_profile ON extension_profile_selections (profile_id);

-- One package present in one profile. Present, enabled, pinned version, granted and configured
-- are separate facts: the row, enabled/enabled_parts, active_version, grants (P4), settings.
CREATE TABLE extension_installs (
    -- New on every reinstall, so nothing bound to an old install revives.
    id UUID PRIMARY KEY,
    profile_id UUID NOT NULL REFERENCES extension_profiles (id) ON DELETE CASCADE,
    package_id TEXT NOT NULL CHECK (length(package_id) <= 128),
    state TEXT NOT NULL CHECK (state IN ('installing', 'installed', 'needs_attention', 'removing', 'removed')),
    enabled BOOLEAN NOT NULL DEFAULT FALSE,
    -- NULL = every part; otherwise the part ids that are on.
    enabled_parts TEXT[],
    -- The pinned release. Only its code is loaded and routed.
    active_version TEXT NOT NULL CHECK (length(active_version) <= 64),
    -- The release rollback returns to; NULL after install and after a rollback.
    previous_version TEXT CHECK (length(previous_version) <= 64),
    -- NULL = nothing waits; otherwise the restart the committed change waits for.
    restart_scope TEXT CHECK (restart_scope IN ('client_reload', 'agent_session', 'computer')),
    -- Optimistic concurrency token of the row.
    revision BIGINT NOT NULL DEFAULT 0 CHECK (revision >= 0),
    -- Enable, disable, update, rollback, remove and part changes add 1. Older deliveries are dropped.
    generation BIGINT NOT NULL DEFAULT 1 CHECK (generation >= 1),
    -- Written only by the permission broker: a grant revocation adds 1.
    authority_epoch BIGINT NOT NULL DEFAULT 1 CHECK (authority_epoch >= 1),
    created_by TEXT REFERENCES "User" (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Set together with state = 'removed'. The row stays as a tombstone.
    removed_at TIMESTAMPTZ,
    CHECK ((state = 'removed') = (removed_at IS NOT NULL)),
    CHECK (NOT enabled OR state = 'installed')
);

-- One live install per package and profile; tombstones do not count.
CREATE UNIQUE INDEX extension_installs_live ON extension_installs (profile_id, package_id) WHERE removed_at IS NULL;
-- Revocation fan-out: which live installs pin a package.
CREATE INDEX extension_installs_package ON extension_installs (package_id) WHERE removed_at IS NULL;
-- Tombstone sweep.
CREATE INDEX extension_installs_removed ON extension_installs (removed_at) WHERE removed_at IS NOT NULL;

-- Settings of one install. Values of manifest fields marked secret never reach this row.
CREATE TABLE extension_install_settings (
    install_id UUID PRIMARY KEY REFERENCES extension_installs (id) ON DELETE CASCADE,
    settings JSONB NOT NULL CHECK (pg_column_size(settings) <= 65536),
    schema_version INT NOT NULL CHECK (schema_version >= 0),
    revision BIGINT NOT NULL DEFAULT 0 CHECK (revision >= 0),
    user_id TEXT REFERENCES "User" (id) ON DELETE SET NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- What an update saved and a rollback restores. The newest row of an install is the one in force.
CREATE TABLE extension_install_snapshots (
    id UUID PRIMARY KEY,
    install_id UUID NOT NULL REFERENCES extension_installs (id) ON DELETE CASCADE,
    operation_id UUID NOT NULL,
    version TEXT NOT NULL,
    enabled BOOLEAN NOT NULL,
    enabled_parts TEXT[],
    settings JSONB CHECK (settings IS NULL OR pg_column_size(settings) <= 65536),
    settings_schema_version INT,
    settings_revision BIGINT,
    data_version INT NOT NULL CHECK (data_version >= 0),
    -- The grant set as the permission broker serialized it: ids and capability names, no secrets.
    grants JSONB NOT NULL CHECK (pg_column_size(grants) <= 65536),
    -- Whether the package data rows were copied into extension_data_snapshots.
    data_copied BOOLEAN NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (install_id, operation_id),
    CHECK ((settings IS NULL) = (settings_schema_version IS NULL)),
    CHECK ((settings IS NULL) = (settings_revision IS NULL))
);

-- Latest snapshot of an install (rollback).
CREATE INDEX extension_install_snapshots_latest ON extension_install_snapshots (install_id, id DESC);

-- One plan and the apply of it, under the caller-visible plan id. No foreign keys on purpose:
-- the row outlives the profile and the account so the id can never be reused.
CREATE TABLE extension_operations (
    operation_id UUID PRIMARY KEY,
    profile_id UUID NOT NULL,
    user_id TEXT NOT NULL,
    correlation_id UUID NOT NULL,
    -- The change kind, or 'batch' for a plan with several changes.
    kind TEXT NOT NULL CHECK (kind IN (
        'install', 'enable', 'disable', 'update', 'rollback', 'remove', 'configure', 'grant', 'batch'
    )),
    phase TEXT NOT NULL CHECK (phase IN (
        'planned', 'confirmed', 'committed', 'refused', 'restored', 'restore_failed', 'cancelled'
    )),
    -- The plan the caller confirmed: ids, versions and codes. Cleared 90 days after settling.
    plan JSONB CHECK (plan IS NULL OR pg_column_size(plan) <= 16384),
    plan_digest TEXT NOT NULL CHECK (length(plan_digest) = 64),
    profile_revision BIGINT NOT NULL,
    catalog_sequence BIGINT NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    -- The stored ApplyOutcome; a repeated apply returns it.
    outcome JSONB CHECK (outcome IS NULL OR pg_column_size(outcome) <= 4096),
    error_code TEXT,
    claimed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    settled_at TIMESTAMPTZ,
    CHECK (phase <> 'confirmed' OR (claimed_at IS NOT NULL AND settled_at IS NULL))
);

-- Recovery: claims older than the run timeout.
CREATE INDEX extension_operations_confirmed ON extension_operations (claimed_at) WHERE phase = 'confirmed';
-- History of a profile, newest first.
CREATE INDEX extension_operations_profile ON extension_operations (profile_id, created_at DESC, operation_id DESC);
-- Plan retention sweep.
CREATE INDEX extension_operations_plan_retention ON extension_operations (settled_at) WHERE plan IS NOT NULL;

-- Package data keyed by (profile_id, package_id), never by install: disable, update, remove and
-- reinstall keep it. Rollback replaces it with the snapshot; only delete_data removes it.
CREATE TABLE extension_shared_data (
    profile_id UUID NOT NULL REFERENCES extension_profiles (id) ON DELETE CASCADE,
    package_id TEXT NOT NULL,
    key TEXT NOT NULL CHECK (key <> '' AND length(key) <= 256),
    value JSONB NOT NULL CHECK (pg_column_size(value) <= 262144),
    revision BIGINT NOT NULL DEFAULT 0 CHECK (revision >= 0),
    user_id TEXT REFERENCES "User" (id) ON DELETE SET NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (profile_id, package_id, key)
);

-- Data private to one user inside a profile; in a team profile each member has a partition.
CREATE TABLE extension_user_data (
    profile_id UUID NOT NULL REFERENCES extension_profiles (id) ON DELETE CASCADE,
    package_id TEXT NOT NULL,
    user_id TEXT NOT NULL REFERENCES "User" (id) ON DELETE CASCADE,
    key TEXT NOT NULL CHECK (key <> '' AND length(key) <= 256),
    value JSONB NOT NULL CHECK (pg_column_size(value) <= 262144),
    revision BIGINT NOT NULL DEFAULT 0 CHECK (revision >= 0),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (profile_id, package_id, user_id, key)
);

-- Account deletion cascades through this column; the primary key does not lead with it.
CREATE INDEX extension_user_data_user ON extension_user_data (user_id);

-- Package data rows copied by the last update of an install whose dataVersion changed. One set per
-- install; the next update replaces it, rollback consumes it, delete_data removes it.
CREATE TABLE extension_data_snapshots (
    install_id UUID NOT NULL REFERENCES extension_installs (id) ON DELETE CASCADE,
    audience TEXT NOT NULL CHECK (audience IN ('shared', 'user')),
    -- Set for audience 'user' only. No foreign key: a deleted account's rows are dropped by the
    -- next update or rollback of the install, and the snapshot never serves reads.
    user_id TEXT,
    key TEXT NOT NULL CHECK (key <> '' AND length(key) <= 256),
    value JSONB NOT NULL CHECK (pg_column_size(value) <= 262144),
    revision BIGINT NOT NULL CHECK (revision >= 0),
    CHECK ((audience = 'user') = (user_id IS NOT NULL))
);

CREATE UNIQUE INDEX extension_data_snapshots_key
    ON extension_data_snapshots (install_id, audience, COALESCE(user_id, ''), key);

-- ===== Authority (P4) =====
-- * No table here has a foreign key. Grants, consents, revocations, leases and audit rows outlive the install, the
--   profile and the account: a revoked grant and a bumped epoch are what keep an old proof dead, and a lease
--   carries a cleanup obligation the host must finish without the package.
-- * Terminal lease rows are deleted 30 days after terminal_at by the lease sweep.
-- * Audit rows are deleted after 400 days by the retention sweep only. Allow marks older than 2 hours are deleted
--   by the same sweep.

CREATE TABLE extension_team_policies (
    team_id            UUID        NOT NULL,
    package_id         TEXT        NOT NULL,
    effect             TEXT        NOT NULL CHECK (effect IN ('allow', 'deny')),
    -- Capability names a member may grant and use. NULL means no ceiling.
    permission_ceiling TEXT[]      NULL,
    updated_by         TEXT        NOT NULL,
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (team_id, package_id)
);

-- Policy reads go by package for every team of a user.
CREATE INDEX extension_team_policies_package_idx ON extension_team_policies (package_id);

CREATE TABLE extension_consents (
    id           UUID        PRIMARY KEY,
    operation_id UUID        NOT NULL,
    -- Lowercase hex SHA-256, the same text as extension_operations.plan_digest.
    plan_digest  TEXT        NOT NULL CHECK (plan_digest ~ '^[0-9a-f]{64}$'),
    profile_id   UUID        NOT NULL,
    -- A person in a signed-in session. Programs never write this table.
    granted_by   TEXT        NOT NULL,
    granted_at   TIMESTAMPTZ NOT NULL,
    expires_at   TIMESTAMPTZ NOT NULL,
    used_at      TIMESTAMPTZ NULL,
    -- The grant set the person approved: [{packageId, grant}], equal to the plan's set at redemption.
    grants       JSONB       NOT NULL CHECK (jsonb_typeof(grants) = 'array' AND pg_column_size(grants) <= 65536),
    CONSTRAINT extension_consents_once UNIQUE (operation_id, plan_digest, granted_by)
);

CREATE TABLE extension_grants (
    id                    UUID        PRIMARY KEY,
    install_id            UUID        NOT NULL,
    user_id               TEXT        NOT NULL,
    audience              TEXT        NOT NULL CHECK (audience IN ('self', 'team')),
    capability            TEXT        NOT NULL,
    -- Canonical JSON of the Scope enum.
    scope                 JSONB       NOT NULL,
    -- Canonical JSON of the Validity enum.
    validity              JSONB       NOT NULL,
    consent_id            UUID        NOT NULL,
    granted_for_version   TEXT        NOT NULL,
    created_at            TIMESTAMPTZ NOT NULL,
    consumed_at           TIMESTAMPTZ NULL,
    consumed_by_operation UUID        NULL,
    revoked_at            TIMESTAMPTZ NULL,
    revoked_by            TEXT        NULL,
    CHECK ((consumed_at IS NULL) = (consumed_by_operation IS NULL)),
    CHECK ((revoked_at IS NULL) = (revoked_by IS NULL))
);

-- One live grant per (install, user, capability, scope). Revoked and consumed rows stay as marks.
CREATE UNIQUE INDEX extension_grants_live_idx
    ON extension_grants (install_id, user_id, capability, scope)
    WHERE revoked_at IS NULL AND consumed_at IS NULL;

-- The decision snapshot reads every grant of one install, revoked ones included.
CREATE INDEX extension_grants_install_idx ON extension_grants (install_id, capability);

CREATE TABLE extension_grant_revocations (
    operation_id    UUID        PRIMARY KEY,
    install_id      UUID        NOT NULL,
    capabilities    TEXT[]      NOT NULL,
    revoked_grants  UUID[]      NOT NULL,
    stopping_leases UUID[]      NOT NULL,
    authority_epoch BIGINT      NOT NULL,
    revoked_by      TEXT        NOT NULL,
    committed_at    TIMESTAMPTZ NOT NULL
);

CREATE TABLE extension_leases (
    id               UUID        PRIMARY KEY,
    operation_id     UUID        NOT NULL UNIQUE,
    install_id       UUID        NOT NULL,
    package_id       TEXT        NOT NULL,
    package_version  TEXT        NOT NULL,
    profile_id       UUID        NOT NULL,
    user_id          TEXT        NOT NULL,
    team_id          UUID        NULL,
    origin           JSONB       NOT NULL,
    -- The harness id the runtime registers with at the runtime gateway (harness_id::HarnessId).
    machine_id       UUID        NOT NULL,
    executor_boot_id UUID        NULL,
    resource_kind    TEXT        NOT NULL,
    resource_key     TEXT        NOT NULL,
    capability       TEXT        NOT NULL,
    exclusive        BOOLEAN     NOT NULL DEFAULT TRUE,
    -- SHA-256 of the instance key. The key itself is never stored.
    instance_hash    BYTEA       NOT NULL CHECK (octet_length(instance_hash) = 32),
    credential_hash  BYTEA       NULL CHECK (credential_hash IS NULL OR octet_length(credential_hash) = 32),
    authority_epoch  BIGINT      NOT NULL,
    state            TEXT        NOT NULL CHECK (state IN (
                         'intent', 'applying', 'unverified', 'active', 'unknown',
                         'stopping', 'released', 'expired', 'cleanup_due', 'failed')),
    stop_reason      TEXT        NULL CHECK (stop_reason IN ('requested', 'revoked', 'deadline', 'removed')),
    -- First-party cleanup method and its arguments. Never package code.
    cleanup          JSONB       NOT NULL,
    expires_at       TIMESTAMPTZ NOT NULL,
    idle_seconds     INT         NULL,
    created_at       TIMESTAMPTZ NOT NULL,
    updated_at       TIMESTAMPTZ NOT NULL,
    terminal_at      TIMESTAMPTZ NULL,
    CHECK ((terminal_at IS NULL) = (state NOT IN ('released', 'expired', 'failed')))
);

-- At most one live lease per (machine, resource key). A second thread gets resource_busy.
CREATE UNIQUE INDEX extension_leases_live_key_idx
    ON extension_leases (machine_id, resource_key)
    WHERE state NOT IN ('released', 'expired', 'failed');

-- Live-lease quota per install, checked inside the create transaction; removal and revocation by install.
CREATE INDEX extension_leases_install_live_idx
    ON extension_leases (install_id)
    WHERE state NOT IN ('released', 'expired', 'failed');

-- Sweep: rows past their deadline.
CREATE INDEX extension_leases_due_idx
    ON extension_leases (expires_at)
    WHERE state IN ('intent', 'applying', 'unverified', 'active', 'unknown');

-- Sweep: cleanups to drive.
CREATE INDEX extension_leases_stopping_idx
    ON extension_leases (updated_at)
    WHERE state IN ('stopping', 'cleanup_due');

-- Retention.
CREATE INDEX extension_leases_terminal_idx
    ON extension_leases (terminal_at)
    WHERE terminal_at IS NOT NULL;

CREATE TABLE extension_audit (
    id             UUID        PRIMARY KEY,
    occurred_at    TIMESTAMPTZ NOT NULL,
    correlation_id UUID        NULL,
    operation_id   UUID        NULL,
    actor_id       TEXT        NULL,
    subject_id     TEXT        NULL,
    team_id        UUID        NULL,
    profile_id     UUID        NULL,
    install_id     UUID        NULL,
    package_id     TEXT        NULL,
    version        TEXT        NULL,
    lease_id       UUID        NULL,
    capability     TEXT        NULL,
    decision_id    UUID        NULL,
    action         TEXT        NOT NULL CHECK (action IN (
                       'install', 'configure', 'enable', 'disable', 'update', 'rollback', 'remove',
                       'delete_data', 'grant', 'revoke', 'consent', 'policy_decision', 'call', 'start',
                       'stop', 'error', 'lease_create', 'lease_confirm', 'lease_release', 'cleanup',
                       'revocation_applied', 'profile_create', 'profile_clone', 'profile_export',
                       'profile_import', 'profile_delete')),
    decision       TEXT        NULL CHECK (decision IN ('allow', 'deny')),
    result_code    TEXT        NULL,
    -- Allow-listed keys with numbers only, at most 2 KiB. No secret, text, token, argument, result or setting.
    detail         JSONB       NOT NULL DEFAULT '{}'::jsonb CHECK (pg_column_size(detail) <= 2048)
);

CREATE INDEX extension_audit_install_time_idx ON extension_audit (install_id, occurred_at);
CREATE INDEX extension_audit_occurred_idx ON extension_audit (occurred_at);

-- First allow per (install, capability) per hour. The insert into this table and the audit row are one statement.
CREATE TABLE extension_audit_allow_marks (
    install_id UUID        NOT NULL,
    capability TEXT        NOT NULL,
    hour       TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (install_id, capability, hour)
);

-- 24-hour idempotency dedup for `model.complete` (contract 16, C3): a repeated key within 24 hours returns the
-- stored response without invoking the model or recording a second `ai_usage` row.
CREATE TABLE extension_model_call_dedup (
    install_id      UUID        NOT NULL REFERENCES extension_installs (id) ON DELETE CASCADE,
    idempotency_key TEXT        NOT NULL CHECK (length(idempotency_key) BETWEEN 1 AND 256),
    response_text   TEXT        NOT NULL CHECK (octet_length(response_text) <= 65536),
    response_bytes  INTEGER     NOT NULL CHECK (response_bytes >= 0 AND response_bytes <= 65536),
    created_at      TIMESTAMPTZ NOT NULL,
    expires_at      TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (install_id, idempotency_key)
);

CREATE INDEX extension_model_call_dedup_expires_idx ON extension_model_call_dedup (expires_at);
