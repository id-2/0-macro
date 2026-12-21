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

-- What a team's admins let its members' bots spend in a day: a row for a
-- member, or without one for the team. It only lowers `bot_daily_limit`.
CREATE TABLE bot_team_limit (
    team_id UUID NOT NULL REFERENCES team (id) ON DELETE CASCADE,
    user_id TEXT REFERENCES "User" (id) ON DELETE CASCADE ON UPDATE CASCADE,
    limit_micros BIGINT NOT NULL CHECK (limit_micros >= 0),
    -- The admin who set it. It outlives their account.
    set_by TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT bot_team_limit_scope_unique UNIQUE NULLS NOT DISTINCT (team_id, user_id)
);

CREATE INDEX bot_team_limit_user_idx ON bot_team_limit (user_id) WHERE user_id IS NOT NULL;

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

-- When a routine whose run found the rest of the limit set aside for others may
-- be tried again. Its firing or event stays due. No default: no rewrite.
ALTER TABLE scheduled_action
    ADD COLUMN postponed_until TIMESTAMPTZ;

COMMENT ON COLUMN scheduled_action.postponed_until IS
    'Not started before this: the owner''s runs in progress may still spend what is left of the daily limit.';

-- What a run that was put off already found out about the events it gave back.
-- Constant default: no rewrite.
ALTER TABLE scheduled_action_event_run
    ADD COLUMN condition_met BOOLEAN NOT NULL DEFAULT FALSE;

COMMENT ON COLUMN scheduled_action_event_run.condition_met IS
    'Its routine''s conditions were found to hold for it before its run was put off, so they aren''t checked, and paid for, again.';
