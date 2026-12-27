-- Evidence for an agent's result: an append-only, hash-chained log per session.
-- See docs/design/agent-result-evidence.md.
SET LOCAL lock_timeout = '5s';

CREATE TABLE agent_result_evidence (
    agent_session_id uuid PRIMARY KEY REFERENCES agent_session (id) ON DELETE CASCADE,
    event_count bigint NOT NULL,
    head_hash bytea NOT NULL
);

CREATE TABLE agent_result_evidence_event (
    agent_session_id uuid NOT NULL REFERENCES agent_result_evidence (agent_session_id) ON DELETE CASCADE,
    sequence bigint NOT NULL,
    kind text NOT NULL,
    -- Text, not jsonb: the hash covers these exact bytes.
    payload text NOT NULL,
    recorded_at timestamptz NOT NULL,
    hash bytea NOT NULL,
    PRIMARY KEY (agent_session_id, sequence)
);

-- The last event of a kind.
CREATE INDEX agent_result_evidence_event_kind_idx
    ON agent_result_evidence_event (agent_session_id, kind, sequence DESC);

CREATE FUNCTION agent_result_evidence_event_refuse_update() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'agent_result_evidence_event is append-only';
END
$$;

CREATE TRIGGER agent_result_evidence_event_append_only
    BEFORE UPDATE ON agent_result_evidence_event
    FOR EACH ROW EXECUTE FUNCTION agent_result_evidence_event_refuse_update();
