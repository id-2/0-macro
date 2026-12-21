SET LOCAL lock_timeout = '3s';

-- Open sponsored runs of scheduled agent steps. The scheduler opens a row
-- after live consent passes and closes it when the step finishes or is
-- cancelled. While a bot has an open, unexpired row, its brain calls must
-- carry a valid signed binding to that run; the binding itself is never
-- stored here.
CREATE TABLE scheduled_sponsorship_runs (
    run_id UUID PRIMARY KEY,
    scheduled_action_id UUID NOT NULL,
    bot_id UUID NOT NULL,
    payer_user_id TEXT NOT NULL,
    terms_version BIGINT NOT NULL,
    membership_generation BIGINT NOT NULL CHECK (membership_generation >= 0),
    opened_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL,
    closed_at TIMESTAMPTZ
);

CREATE INDEX scheduled_sponsorship_runs_open_bot_idx
    ON scheduled_sponsorship_runs (bot_id)
    WHERE closed_at IS NULL;

ALTER TABLE scheduled_sponsorship_runs
    ADD CONSTRAINT scheduled_sponsorship_runs_action_fkey
    FOREIGN KEY (scheduled_action_id) REFERENCES scheduled_action (id) ON DELETE CASCADE NOT VALID;
