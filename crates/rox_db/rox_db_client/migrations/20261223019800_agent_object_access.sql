-- The foreign keys to "User" briefly lock it against writes; don't queue
-- behind a long transaction.
SET LOCAL lock_timeout = '5s';

-- What an agent may do with one person's objects of a kind, separate from
-- whether it may read them: hidden < discover < read_metadata <
-- read_fragment < read_content < modify. external_model is orthogonal: may
-- content the agent reads be sent to an external model.
--
-- A person's standing level for one agent and object kind. No row means the
-- agent keeps the access it had before graded levels existed (read_content
-- with external model use), so existing agents are unchanged until the
-- person lowers it. read_fragment needs a selector, so it is never a default.
CREATE TABLE agent_object_access_defaults (
    agent_user_id TEXT NOT NULL REFERENCES "User"(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL REFERENCES "User"(id) ON DELETE CASCADE,
    object_kind TEXT NOT NULL CHECK (object_kind IN ('email_message','document')),
    level TEXT NOT NULL CHECK (level IN (
        'hidden','discover','read_metadata','read_content','modify'
    )),
    external_model BOOLEAN NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (agent_user_id, user_id, object_kind)
);
-- Account deletion cascades through this key.
CREATE INDEX agent_object_access_defaults_user ON agent_object_access_defaults(user_id);

-- An agent's ask to one person for a level on one of their objects, for one
-- task. reason is the agent's untrusted text, shown quoted, never logged. An
-- open request past expires_at is expired, marked lazily.
CREATE TABLE agent_object_access_requests (
    id UUID PRIMARY KEY,
    agent_user_id TEXT NOT NULL REFERENCES "User"(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL REFERENCES "User"(id) ON DELETE CASCADE,
    object_kind TEXT NOT NULL CHECK (object_kind IN ('email_message','document')),
    object_id TEXT NOT NULL CHECK (char_length(object_id) BETWEEN 1 AND 200),
    level TEXT NOT NULL CHECK (level IN (
        'discover','read_metadata','read_fragment','read_content','modify'
    )),
    fragment JSONB,
    external_model BOOLEAN NOT NULL,
    task_id UUID NOT NULL,
    reason TEXT NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 500),
    status TEXT NOT NULL CHECK (status IN ('open','approved','denied','expired')),
    answered_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL,
    CHECK ((level = 'read_fragment') = (fragment IS NOT NULL)),
    CHECK ((answered_at IS NOT NULL) = (status IN ('approved','denied')))
);
-- One open ask per agent, person, object, level and task.
CREATE UNIQUE INDEX agent_object_access_requests_open
    ON agent_object_access_requests(agent_user_id, user_id, object_kind, object_id, level, task_id)
    WHERE status = 'open';
-- Agent deletion cascades through this key.
CREATE INDEX agent_object_access_requests_agent ON agent_object_access_requests(agent_user_id);
-- The person's open asks, newest first; account deletion cascades through it.
CREATE INDEX agent_object_access_requests_user
    ON agent_object_access_requests(user_id, created_at DESC);

-- A level a person granted an agent on one of their objects. Without a task
-- it is the object's standing level and replaces the kind's default (at most
-- one unrevoked per agent, person and object); with a task, from an approved request, it
-- adds to that level only while the agent works on that task.
CREATE TABLE agent_object_access_grants (
    id UUID PRIMARY KEY,
    agent_user_id TEXT NOT NULL REFERENCES "User"(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL REFERENCES "User"(id) ON DELETE CASCADE,
    object_kind TEXT NOT NULL CHECK (object_kind IN ('email_message','document')),
    object_id TEXT NOT NULL CHECK (char_length(object_id) BETWEEN 1 AND 200),
    level TEXT NOT NULL CHECK (level IN (
        'hidden','discover','read_metadata','read_fragment','read_content','modify'
    )),
    fragment JSONB,
    external_model BOOLEAN NOT NULL,
    task_id UUID,
    request_id UUID REFERENCES agent_object_access_requests(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    CHECK ((level = 'read_fragment') = (fragment IS NOT NULL)),
    CHECK (task_id IS NOT NULL OR request_id IS NULL)
);
-- What an agent holds on one of a person's objects; agent deletion cascades
-- through it.
CREATE INDEX agent_object_access_grants_object
    ON agent_object_access_grants(agent_user_id, user_id, object_kind, object_id);
CREATE UNIQUE INDEX agent_object_access_grants_standing
    ON agent_object_access_grants(agent_user_id, user_id, object_kind, object_id)
    WHERE task_id IS NULL AND revoked_at IS NULL;
-- Account deletion cascades through this key.
CREATE INDEX agent_object_access_grants_user ON agent_object_access_grants(user_id);
-- Request deletion sets request_id to NULL through this key.
CREATE INDEX agent_object_access_grants_request
    ON agent_object_access_grants(request_id)
    WHERE request_id IS NOT NULL;

-- Every refusal, for the person to inspect: who, which object, what was
-- needed and why it was refused. Never any of the object's content.
CREATE TABLE agent_object_access_denials (
    id UUID PRIMARY KEY,
    agent_user_id TEXT NOT NULL REFERENCES "User"(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL REFERENCES "User"(id) ON DELETE CASCADE,
    object_kind TEXT NOT NULL CHECK (object_kind IN ('email_message','document')),
    object_id TEXT NOT NULL CHECK (char_length(object_id) BETWEEN 1 AND 200),
    need TEXT NOT NULL CHECK (need IN (
        'discover','read_metadata','read_fragment','read_content','modify','external_model'
    )),
    reason TEXT NOT NULL CHECK (reason IN ('below_level','outside_task','external_model')),
    task_id UUID,
    decided_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
-- The person's log, newest first; account deletion cascades through it.
CREATE INDEX agent_object_access_denials_user
    ON agent_object_access_denials(user_id, decided_at DESC);
-- Agent deletion cascades through this key.
CREATE INDEX agent_object_access_denials_agent ON agent_object_access_denials(agent_user_id);
