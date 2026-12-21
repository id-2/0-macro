-- Temporary enables: an `enable` with a time to live writes one row; the expiry job turns the install back to
-- the recorded state. A row counts only while `closed_at` is null and `armed_generation` equals the install's
-- generation, so a later enable or disable by hand outlives it.
CREATE TABLE extension_temporary_enables (
    id                UUID        PRIMARY KEY,
    install_id        UUID        NOT NULL REFERENCES extension_installs (id) ON DELETE CASCADE,
    profile_id        UUID        NOT NULL,
    package_id        TEXT        NOT NULL,
    expires_at        TIMESTAMPTZ NOT NULL,
    -- The state the expiry restores.
    revert_enabled    BOOLEAN     NOT NULL,
    revert_parts      TEXT[]      NULL,
    armed_generation  BIGINT      NOT NULL,
    operation_id      UUID        NOT NULL,
    armed_by          TEXT        NOT NULL,
    actor_kind        TEXT        NOT NULL CHECK (actor_kind IN ('person', 'program')),
    consent_required  BOOLEAN     NOT NULL DEFAULT false,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    closed_at         TIMESTAMPTZ NULL
);

-- At most one open row per install.
CREATE UNIQUE INDEX extension_temporary_enables_open_idx
    ON extension_temporary_enables (install_id)
    WHERE closed_at IS NULL;

-- The expiry job reads open rows by time.
CREATE INDEX extension_temporary_enables_due_idx
    ON extension_temporary_enables (expires_at)
    WHERE closed_at IS NULL;

ALTER TABLE extension_audit
    DROP CONSTRAINT extension_audit_action_check,
    ADD CONSTRAINT extension_audit_action_check CHECK (action IN (
        'install', 'configure', 'enable', 'disable', 'update', 'rollback', 'remove',
        'delete_data', 'grant', 'revoke', 'consent', 'policy_decision', 'call', 'start',
        'stop', 'error', 'lease_create', 'lease_confirm', 'lease_release', 'cleanup',
        'revocation_applied', 'profile_create', 'profile_clone', 'profile_export',
        'profile_import', 'profile_delete', 'expire')) NOT VALID;
