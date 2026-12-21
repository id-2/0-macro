-- Foreign keys briefly lock the tables they name against writes; give up
-- instead of queueing in front of others.
SET LOCAL lock_timeout = '5s';

-- The browsers personal bots have open, what the owner was asked to do in one,
-- and the sites a bot needs them to sign in to. New tables only, owned by
-- crates/ai/cloud_agents/bots. A row goes a day after its browser is closed
-- and paid for; the cascades cover hard deletes of a bot.

-- One browser. The row comes first, with what the owner's daily limit sets
-- aside for it, and gets its runtime's id once the browser is open.
CREATE TABLE bot_browser_sessions (
    id UUID PRIMARY KEY,
    bot_id UUID NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
    -- The bot's owner, who pays.
    user_id TEXT NOT NULL,
    agent_session_id UUID NOT NULL,
    -- The routine's run it was opened in, when the daily limit admitted one.
    run_id UUID,
    routine_id UUID,
    routine_root_id UUID,
    -- The runtime's id, and the browser package's own record of the session.
    -- `revision` goes up with every write of the record.
    browser_session_id TEXT,
    record JSONB,
    revision BIGINT NOT NULL DEFAULT 0,
    price_per_hour_micros BIGINT NOT NULL,
    -- NULL until the limit admits it.
    reserved_micros BIGINT,
    -- The time and money recorded in ai_usage so far.
    charged_secs BIGINT NOT NULL DEFAULT 0,
    charged_micros BIGINT NOT NULL DEFAULT 0,
    opened_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Closed, and all of its time recorded.
    finished_at TIMESTAMPTZ,
    CONSTRAINT bot_browser_sessions_runtime_id_unique UNIQUE (bot_id, browser_session_id)
);

CREATE INDEX bot_browser_sessions_unfinished_idx
    ON bot_browser_sessions (user_id) WHERE finished_at IS NULL;

-- An agent session has one browser at a time.
CREATE UNIQUE INDEX bot_browser_sessions_one_open_idx
    ON bot_browser_sessions (agent_session_id) WHERE finished_at IS NULL;

-- What a bot asked its owner to do in its browser. A run waits for the answer,
-- and a conversation is told it once (`told_at`).
CREATE TABLE bot_browser_requests (
    id TEXT PRIMARY KEY,
    browser_id UUID NOT NULL REFERENCES bot_browser_sessions (id) ON DELETE CASCADE,
    agent_session_id UUID NOT NULL,
    -- The listed site the page belonged to.
    site TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'waiting'
        CHECK (status IN ('waiting', 'completed', 'cancelled', 'expired', 'interrupted')),
    asked_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    ended_at TIMESTAMPTZ,
    told_at TIMESTAMPTZ
);

CREATE INDEX bot_browser_requests_session_idx ON bot_browser_requests (agent_session_id);
CREATE INDEX bot_browser_requests_browser_idx ON bot_browser_requests (browser_id);
CREATE INDEX bot_browser_requests_untold_idx
    ON bot_browser_requests (ended_at) WHERE told_at IS NULL AND ended_at IS NOT NULL;

-- A site the owner was asked to sign in to and didn't. No run opens a browser
-- on it until they have.
CREATE TABLE bot_browser_login_holds (
    bot_id UUID NOT NULL,
    site TEXT NOT NULL,
    held_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (bot_id, site),
    FOREIGN KEY (bot_id, site) REFERENCES bot_browser_sites (bot_id, site) ON DELETE CASCADE
);
