-- Wave 0 governance v2 tables (U14, U17, U18, U19, U20, U26).
-- Idempotent so re-runs are safe.

SET LOCAL lock_timeout = '5s';

-- U14: Human overrides for exclusive UI slot holders.
-- Checked before Rule v1 lexicographic min.
-- `choice` is 'auto', 'builtin', or a '<package_id>'.
CREATE TABLE IF NOT EXISTS extension_slot_holder_overrides (
    profile_id UUID        NOT NULL REFERENCES extension_profiles (id) ON DELETE CASCADE,
    slot_id    TEXT        NOT NULL CHECK (length(slot_id) > 0 AND length(slot_id) <= 128),
    qualifier  TEXT        NOT NULL DEFAULT '' CHECK (length(qualifier) <= 128),
    choice     TEXT        NOT NULL CHECK (length(choice) > 0 AND length(choice) <= 128),
    updated_by TEXT        NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (profile_id, slot_id, qualifier)
);

-- U26: Per-contribution disable switches keyed by `(install_id, contribution_id)`.
-- Survives updates because updates preserve `install_id`.
CREATE TABLE IF NOT EXISTS extension_contribution_disables (
    install_id      UUID        NOT NULL REFERENCES extension_installs (id) ON DELETE CASCADE,
    contribution_id TEXT        NOT NULL CHECK (length(contribution_id) > 0 AND length(contribution_id) <= 128),
    disabled        BOOLEAN     NOT NULL DEFAULT TRUE,
    updated_by      TEXT        NOT NULL,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (install_id, contribution_id)
);

-- U18: Personal declarative extension drafts (max 5 active drafts, <= 24h TTL per user).
CREATE TABLE IF NOT EXISTS extension_drafts (
    id            UUID        PRIMARY KEY,
    user_id       TEXT        NOT NULL,
    package_id    TEXT        NOT NULL CHECK (length(package_id) > 0 AND length(package_id) <= 128),
    manifest_json JSONB       NOT NULL,
    expires_at    TIMESTAMPTZ NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS extension_drafts_user_expires
    ON extension_drafts (user_id, expires_at);

-- U20: Single active extension theme per profile (WCAG >= 4.5:1 validated before write).
CREATE TABLE IF NOT EXISTS extension_active_theme (
    profile_id  UUID        PRIMARY KEY REFERENCES extension_profiles (id) ON DELETE CASCADE,
    package_id  TEXT        NOT NULL CHECK (length(package_id) > 0 AND length(package_id) <= 128),
    theme_id    TEXT        NOT NULL CHECK (length(theme_id) > 0 AND length(theme_id) <= 128),
    tokens_json JSONB       NOT NULL,
    updated_by  TEXT        NOT NULL,
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- U17: Per-contribution health and timing reports surfaced in diagnostics.
CREATE TABLE IF NOT EXISTS extension_health_reports (
    install_id      UUID        NOT NULL REFERENCES extension_installs (id) ON DELETE CASCADE,
    contribution_id TEXT        NOT NULL CHECK (length(contribution_id) > 0 AND length(contribution_id) <= 128),
    error_message   TEXT        NULL,
    occurred_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    activation_ms   INTEGER     NULL CHECK (activation_ms IS NULL OR activation_ms >= 0),
    chunk_bytes     BIGINT      NULL CHECK (chunk_bytes IS NULL OR chunk_bytes >= 0),
    PRIMARY KEY (install_id, contribution_id)
);
