-- Foreign keys briefly lock the tables they name against writes; give up
-- instead of queueing in front of others.
SET LOCAL lock_timeout = '5s';

-- The extension tools a routine's agent step named, bound to the session the
-- step runs in. A routine session's turns are offered these and no other
-- extension tool; one without a row is offered none.
CREATE TABLE routine_session_extension_tools (
    session_id UUID PRIMARY KEY REFERENCES agent_session (id) ON DELETE CASCADE,
    tools TEXT[] NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
