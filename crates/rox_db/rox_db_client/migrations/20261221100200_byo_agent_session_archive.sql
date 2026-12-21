-- External transcripts are not live agent_session rows or ACP logs. They have
-- no runtime, bot, workspace, credential, or share grants.
CREATE TABLE byo_agent_session_archive (
    id uuid PRIMARY KEY,
    owner_id text NOT NULL REFERENCES "User"(id) ON UPDATE CASCADE ON DELETE CASCADE,
    run_id uuid NOT NULL REFERENCES byo_onboarding_run(id) ON DELETE CASCADE,
    source text NOT NULL,
    external_id text NOT NULL,
    title text NOT NULL,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL,
    archived_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    messages jsonb NOT NULL CHECK (jsonb_typeof(messages) = 'array'),
    search_text tsvector GENERATED ALWAYS AS (
        to_tsvector('simple'::regconfig, title || ' ' || source) ||
        jsonb_to_tsvector('simple'::regconfig, jsonb_path_query_array(messages, '$[*].content'), '["string"]'::jsonb)
    ) STORED,
    UNIQUE (owner_id, source, external_id)
);
CREATE INDEX byo_agent_session_archive_history
    ON byo_agent_session_archive (owner_id, updated_at DESC, id DESC);
CREATE INDEX byo_agent_session_archive_search
    ON byo_agent_session_archive USING gin (search_text);
CREATE INDEX byo_agent_session_archive_run ON byo_agent_session_archive (run_id);

-- The ID is reserved before the sandbox provisions. It has no FK to the live
-- session so provisioning does not require holding a database transaction.
-- Reads only return a link once the live row exists and has the same owner.
CREATE TABLE byo_agent_session_continuation (
    session_id uuid PRIMARY KEY,
    archive_id uuid NOT NULL REFERENCES byo_agent_session_archive(id) ON DELETE CASCADE
);
CREATE INDEX byo_agent_session_continuation_archive ON byo_agent_session_continuation (archive_id);

-- Live session IDs can be chosen by callers. Never let that impersonate a
-- transcript ID or another owner's pending continuation. Serialize ID claims
-- with imports and reservation, not with unrelated session updates.
CREATE FUNCTION byo_guard_live_agent_session_id() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_advisory_xact_lock(hashtextextended(NEW.id::text, 9002));
    IF EXISTS (SELECT 1 FROM byo_agent_session_archive WHERE id = NEW.id)
       OR EXISTS (
           SELECT 1 FROM byo_agent_session_continuation c
           JOIN byo_agent_session_archive a ON a.id = c.archive_id
           WHERE c.session_id = NEW.id AND a.owner_id IS DISTINCT FROM NEW.owner_id
       ) THEN
        RAISE unique_violation USING MESSAGE = 'agent session ID already in use', CONSTRAINT = 'agent_session_pkey';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER byo_guard_live_agent_session_id
    BEFORE INSERT ON agent_session
    FOR EACH ROW EXECUTE FUNCTION byo_guard_live_agent_session_id();

CREATE FUNCTION byo_delete_agent_session_continuation() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM byo_agent_session_continuation WHERE session_id = OLD.id;
    RETURN OLD;
END;
$$;
CREATE TRIGGER byo_delete_agent_session_continuation
    AFTER DELETE ON agent_session
    FOR EACH ROW EXECUTE FUNCTION byo_delete_agent_session_continuation();
