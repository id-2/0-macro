-- Trial runs of bots' routines, and runs that wait for their owner without
-- holding a process.
SET LOCAL lock_timeout = '5s';

-- Constant defaults and nullable columns: no rewrite.
ALTER TABLE scheduled_action_run
    ADD COLUMN dry_run BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN dry_run_by_person BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN dry_run_definition TEXT,
    ADD COLUMN waiting_since TIMESTAMPTZ,
    ADD COLUMN waiting_until TIMESTAMPTZ,
    ADD COLUMN waiting_state JSONB,
    ADD COLUMN resumed_at TIMESTAMPTZ,
    ADD COLUMN stop_requested_at TIMESTAMPTZ;

COMMENT ON COLUMN scheduled_action_run.dry_run IS
    'A trial: what it would do outside Rox is only drafted.';
COMMENT ON COLUMN scheduled_action_run.dry_run_by_person IS
    'The owner started the trial themselves. Only such a trial lets the routine be switched on.';
COMMENT ON COLUMN scheduled_action_run.dry_run_definition IS
    'The digest of the task and trigger the trial tried out.';
COMMENT ON COLUMN scheduled_action_run.waiting_since IS
    'When the run last began to wait: what it spent just before may be recorded a little later.';
COMMENT ON COLUMN scheduled_action_run.waiting_until IS
    'Until when the run waits for its owner''s answer with nothing running. NULL while it runs.';
COMMENT ON COLUMN scheduled_action_run.waiting_state IS
    'What the run did before the wait and needs to go on or end after it. NULL while it runs.';
COMMENT ON COLUMN scheduled_action_run.resumed_at IS
    'When the run last went on after a wait.';
COMMENT ON COLUMN scheduled_action_run.stop_requested_at IS
    'When the run was asked to stop, for one that waits and hears nothing.';

-- Built in place: the table was created with the release this ships in.
CREATE INDEX scheduled_action_run_waiting_idx
    ON scheduled_action_run (waiting_until) WHERE waiting_until IS NOT NULL;
CREATE INDEX scheduled_action_run_dry_idx
    ON scheduled_action_run (action_id, started_at DESC) WHERE dry_run;

-- What a trial would have sent, shown to the owner whole. NULL for an action
-- that happened.
ALTER TABLE bot_external_actions
    ADD COLUMN content JSONB;
