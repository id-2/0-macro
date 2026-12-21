-- Foreign keys briefly lock the tables they name against writes; give up
-- instead of queueing in front of others.
SET LOCAL lock_timeout = '5s';

-- What a personal bot may do without its owner, what it asked them, and what
-- it did outside their workspace. New tables only. Bots are soft-deleted, so
-- the cascades cover hard deletes; a deleted bot's session stops at the bot.
--
-- `action_type` has no CHECK: the type is part of the code's policy table, and
-- a release that adds one runs beside the previous release.

-- The owner's choice per type of action. A type without a row has its default.
CREATE TABLE bot_action_modes (
    bot_id UUID NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
    action_type TEXT NOT NULL,
    mode TEXT NOT NULL CHECK (mode IN ('do_it', 'do_if_asked', 'ask_first', 'hand_over')),
    -- Who chose it.
    user_id TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (bot_id, action_type)
);

-- The owner's standing permission to act without asking: the bot's own, or
-- one automation's. `recipients` are who may be reached besides the owner's
-- own addresses. A grant counts only while `user_id` owns the bot.
CREATE TABLE bot_action_grants (
    id UUID PRIMARY KEY,
    bot_id UUID NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
    action_type TEXT NOT NULL,
    automation_id UUID REFERENCES scheduled_action (id) ON DELETE CASCADE,
    recipients TEXT[] NOT NULL DEFAULT '{}',
    user_id TEXT NOT NULL,
    granted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at TIMESTAMPTZ,
    revoked_by TEXT
);

CREATE UNIQUE INDEX bot_action_grants_live_idx
    ON bot_action_grants (bot_id, action_type, automation_id) NULLS NOT DISTINCT
    WHERE revoked_at IS NULL;
CREATE INDEX bot_action_grants_automation_idx
    ON bot_action_grants (automation_id) WHERE automation_id IS NOT NULL;

-- What a bot asked its owner to approve. `digest` hashes `operation` and
-- `content`, so an approval is good for exactly that, once, until
-- `expires_at`.
CREATE TABLE bot_action_requests (
    id UUID PRIMARY KEY,
    bot_id UUID NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
    -- The owner who may answer.
    user_id TEXT NOT NULL,
    agent_session_id UUID NOT NULL REFERENCES agent_session (id) ON DELETE CASCADE,
    action_type TEXT,
    operation TEXT NOT NULL,
    summary TEXT NOT NULL,
    -- `ActionDetails`: what the summary says beside the type and recipients.
    details JSONB NOT NULL DEFAULT '{}',
    recipients TEXT[] NOT NULL DEFAULT '{}',
    content JSONB NOT NULL,
    digest TEXT NOT NULL,
    from_program BOOLEAN NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (
        status IN ('pending', 'approved', 'denied', 'expired', 'cancelled', 'executed')
    ),
    created_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    answered_by TEXT,
    answered_at TIMESTAMPTZ,
    executed_at TIMESTAMPTZ
);

CREATE INDEX bot_action_requests_open_idx
    ON bot_action_requests (bot_id, digest) WHERE status IN ('pending', 'approved');
CREATE INDEX bot_action_requests_session_idx
    ON bot_action_requests (agent_session_id);

-- What a bot did outside its owner's workspace, written before the action, and
-- what its trial runs drafted. It outlives the session and the grant it names.
CREATE TABLE bot_external_actions (
    id UUID PRIMARY KEY,
    bot_id UUID NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
    agent_session_id UUID NOT NULL,
    action_type TEXT,
    summary TEXT NOT NULL,
    -- As above.
    details JSONB NOT NULL DEFAULT '{}',
    recipients TEXT[] NOT NULL DEFAULT '{}',
    outcome TEXT NOT NULL CHECK (outcome IN ('executed', 'draft')),
    grant_id UUID,
    request_id UUID,
    created_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX bot_external_actions_bot_idx
    ON bot_external_actions (bot_id, created_at DESC, id DESC);
CREATE INDEX bot_external_actions_session_idx
    ON bot_external_actions (agent_session_id, created_at, id);
