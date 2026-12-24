-- Idempotent tables for generic extension event deduplication and recurring background tasks (lane W0-C).

CREATE TABLE IF NOT EXISTS extension_event_deliveries (
    event_id        UUID        NOT NULL,
    install_id      UUID        NOT NULL,
    contribution_id TEXT        NOT NULL,
    event_name      TEXT        NOT NULL,
    processed_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (event_id, install_id, contribution_id)
);

CREATE INDEX IF NOT EXISTS extension_event_deliveries_processed_at_idx
    ON extension_event_deliveries (processed_at);

CREATE TABLE IF NOT EXISTS extension_background_tasks (
    install_id      UUID        NOT NULL REFERENCES extension_installs (id) ON DELETE CASCADE,
    contribution_id TEXT        NOT NULL,
    package_id      TEXT        NOT NULL,
    profile_id      UUID        NOT NULL,
    user_id         TEXT        NOT NULL,
    every_seconds   INTEGER     NOT NULL CHECK (every_seconds BETWEEN 60 AND 86400),
    next_run_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_run_at     TIMESTAMPTZ,
    last_status     TEXT,
    last_error      TEXT,
    locked_until    TIMESTAMPTZ,
    PRIMARY KEY (install_id, contribution_id)
);

CREATE INDEX IF NOT EXISTS extension_background_tasks_due_idx
    ON extension_background_tasks (next_run_at);
