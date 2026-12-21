SET LOCAL lock_timeout = '5s';

-- What users' personal bots may spend on background work in a UTC day, in
-- micro-dollars. A row for a user, a team or, with neither, the platform; the
-- most specific one holds, and without any the limit is the one in code.
CREATE TABLE bot_daily_limit (
    user_id TEXT REFERENCES "User" (id) ON DELETE CASCADE ON UPDATE CASCADE,
    team_id UUID REFERENCES team (id) ON DELETE CASCADE,
    limit_micros BIGINT NOT NULL CHECK (limit_micros >= 0),
    updated_by_command_id UUID,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT bot_daily_limit_one_scope CHECK (num_nonnulls(user_id, team_id) <= 1),
    CONSTRAINT bot_daily_limit_scope_unique UNIQUE NULLS NOT DISTINCT (user_id, team_id)
);

CREATE INDEX bot_daily_limit_team_idx ON bot_daily_limit (team_id) WHERE team_id IS NOT NULL;

-- What a bot's owner lets it spend on background work: in a UTC day, and in
-- one run. NULL is no daily cap of its own and the run cap in code.
CREATE TABLE bot_spend_cap (
    bot_id UUID PRIMARY KEY REFERENCES bots (id) ON DELETE CASCADE,
    daily_cap_micros BIGINT CHECK (daily_cap_micros >= 0),
    run_cap_micros BIGINT CHECK (run_cap_micros > 0),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- The limit messages a user was sent, one of each kind a day.
CREATE TABLE bot_limit_notice (
    user_id TEXT NOT NULL REFERENCES "User" (id) ON DELETE CASCADE ON UPDATE CASCADE,
    day DATE NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('warning', 'spent')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, day, kind)
);

-- What the daily limit set aside for a run of a personal bot's routine when it
-- admitted it, which is also the most the run may spend. NULL for every other
-- run, and for one not admitted yet. No default: no rewrite.
ALTER TABLE scheduled_action_run
    ADD COLUMN reserved_micros BIGINT;

COMMENT ON COLUMN scheduled_action_run.reserved_micros IS
    'What the owner''s daily limit for bots set aside for the run: the most it may spend. NULL when the limit doesn''t hold it.';

-- A routine's latest completed runs, for what its runs cost. Built in place:
-- the table was created with the release this ships in.
CREATE INDEX scheduled_action_run_completed_idx
    ON scheduled_action_run (action_id, started_at DESC) WHERE status = 'completed';
