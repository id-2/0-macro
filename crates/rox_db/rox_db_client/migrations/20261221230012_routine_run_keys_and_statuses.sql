-- Foreign keys briefly lock the tables they name against writes; give up
-- instead of queueing in front of others.
SET LOCAL lock_timeout = '5s';

-- Every start of a routine, under what started it: its planned time, the event
-- or, by hand, the run itself. One firing is one row, so it can't run twice,
-- and one routine has at most one row still open. Rows go with their routine.
--
-- `run_id` is the run's claim, session and history record id. A firing taken
-- over after its first attempt died keeps its row and gets the new run's id.
CREATE TABLE scheduled_action_run (
    run_id UUID PRIMARY KEY,
    action_id UUID NOT NULL REFERENCES scheduled_action (id) ON DELETE CASCADE,
    run_key TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN (
        'running', 'waiting_for_owner', 'completed', 'failed',
        'skipped', 'expired', 'limit_reached', 'cancelled'
    )),
    started_at TIMESTAMPTZ NOT NULL,
    finished_at TIMESTAMPTZ,
    CONSTRAINT scheduled_action_run_key_unique UNIQUE (action_id, run_key),
    CONSTRAINT scheduled_action_run_finished CHECK (
        (finished_at IS NULL) = (status IN ('running', 'waiting_for_owner'))
    )
);

CREATE UNIQUE INDEX scheduled_action_run_open_idx
    ON scheduled_action_run (action_id) WHERE finished_at IS NULL;

-- What a run did outside Rox, written before the outside call. A repeat of the
-- firing that finds one here doesn't run its agent again.
CREATE TABLE scheduled_action_run_external_action (
    id UUID PRIMARY KEY,
    action_id UUID NOT NULL,
    run_key TEXT NOT NULL,
    kind TEXT NOT NULL,
    summary TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    FOREIGN KEY (action_id, run_key)
        REFERENCES scheduled_action_run (action_id, run_key) ON DELETE CASCADE
);

CREATE INDEX scheduled_action_run_external_action_run_idx
    ON scheduled_action_run_external_action (action_id, run_key, created_at);
