-- A preview is a real dry run. Retain its claim id for retries and direct
-- reads without changing the meaning of older trials or their run keys.
SET LOCAL lock_timeout = '5s';

CREATE TABLE scheduled_action_trial (
    action_id UUID NOT NULL REFERENCES scheduled_action (id) ON DELETE CASCADE,
    idempotency_key UUID NOT NULL,
    revision BIGINT NOT NULL CHECK (revision > 0),
    run_id UUID NOT NULL UNIQUE REFERENCES scheduled_action_run (run_id) ON DELETE CASCADE,
    admitted_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (action_id, idempotency_key)
);

CREATE INDEX scheduled_action_trial_recent_idx
    ON scheduled_action_trial (action_id, admitted_at DESC, run_id DESC);
