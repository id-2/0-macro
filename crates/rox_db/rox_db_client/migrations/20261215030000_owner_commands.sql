-- Platform ownership is configured outside the database. Neither a staff role
-- nor a command row is an authority to enter the owner area.
SET LOCAL lock_timeout = '3s';

CREATE TABLE owner_command_previews (
    preview_id UUID PRIMARY KEY,
    actor_account_id UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    command_id UUID NOT NULL,
    session_fingerprint BYTEA NOT NULL CHECK (octet_length(session_fingerprint) = 32),
    command_fingerprint BYTEA NOT NULL CHECK (octet_length(command_fingerprint) = 32),
    target_version BIGINT NOT NULL CHECK (target_version >= 0),
    challenge TEXT UNIQUE NOT NULL,
    event_ids BIGINT[] NOT NULL,
    next_before BIGINT,
    expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX owner_command_previews_expiry ON owner_command_previews (expires_at);

-- Historical identifiers deliberately have no cascading reference to a live user.
CREATE TABLE owner_commands (
    command_id UUID PRIMARY KEY,
    request_id UUID UNIQUE NOT NULL,
    preview_id UUID UNIQUE NOT NULL,
    actor_account_id UUID NOT NULL,
    action TEXT NOT NULL,
    target_id UUID NOT NULL,
    generation BIGINT NOT NULL CHECK (generation > 0),
    session_fingerprint BYTEA NOT NULL CHECK (octet_length(session_fingerprint) = 32),
    command_fingerprint BYTEA NOT NULL CHECK (octet_length(command_fingerprint) = 32),
    created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    UNIQUE (target_id, generation)
);

-- The export is delivered by authenticated pull, never through a public URL.
-- Only immutable audit IDs are queued, not a copy of the data or credentials.
CREATE TABLE owner_command_outbox (
    command_id UUID PRIMARY KEY REFERENCES owner_commands(command_id),
    event_ids BIGINT[] NOT NULL,
    next_before BIGINT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    expires_at TIMESTAMPTZ,
    delivered_at TIMESTAMPTZ,
    cancelled_at TIMESTAMPTZ
);

CREATE TABLE owner_audit_events (
    event_id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    request_id UUID NOT NULL,
    phase TEXT NOT NULL CHECK (phase IN ('attempt','result')),
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    actor_account_id UUID,
    operation TEXT NOT NULL,
    action TEXT NOT NULL,
    target_id UUID,
    command_id UUID,
    reason TEXT,
    scope JSONB,
    before_value JSONB,
    after_value JSONB,
    outcome TEXT NOT NULL,
    replay_of UUID,
    UNIQUE (request_id, phase)
);
CREATE INDEX owner_audit_events_action ON owner_audit_events (action, event_id DESC);
CREATE INDEX owner_audit_events_time ON owner_audit_events (occurred_at);
CREATE INDEX owner_audit_events_command ON owner_audit_events (command_id) WHERE command_id IS NOT NULL;

CREATE FUNCTION reject_owner_history_changes() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'owner history is append only' USING ERRCODE = '42501';
END;
$$;
CREATE TRIGGER owner_audit_append_only BEFORE UPDATE OR DELETE OR TRUNCATE ON owner_audit_events
    FOR EACH STATEMENT EXECUTE FUNCTION reject_owner_history_changes();
CREATE TRIGGER owner_commands_append_only BEFORE UPDATE OR DELETE OR TRUNCATE ON owner_commands
    FOR EACH STATEMENT EXECUTE FUNCTION reject_owner_history_changes();
