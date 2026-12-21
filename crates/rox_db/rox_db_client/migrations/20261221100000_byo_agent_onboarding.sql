CREATE TABLE byo_onboarding_run (
    id uuid PRIMARY KEY,
    user_id text NOT NULL REFERENCES "User"(id) ON UPDATE CASCADE ON DELETE CASCADE,
    client text NOT NULL CHECK (client IN ('claude', 'chatgpt', 'cursor', 'cli', 'other')),
    capability text NOT NULL CHECK (capability IN ('local', 'cloud')),
    state text NOT NULL CHECK (state IN ('waiting', 'active', 'complete', 'rolled_back')),
    completed_steps text[] NOT NULL DEFAULT '{}',
    requested_providers text[] NOT NULL DEFAULT '{}',
    preserved_count bigint NOT NULL DEFAULT 0 CHECK (preserved_count >= 0),
    rollback_started_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE UNIQUE INDEX byo_onboarding_run_current ON byo_onboarding_run (user_id)
    WHERE state <> 'rolled_back';
CREATE INDEX byo_onboarding_run_latest ON byo_onboarding_run (user_id, created_at DESC, id DESC);

CREATE TABLE byo_onboarding_item (
    run_id uuid NOT NULL REFERENCES byo_onboarding_run (id) ON DELETE CASCADE,
    kind text NOT NULL,
    item_key text NOT NULL,
    details jsonb NOT NULL DEFAULT '{}',
    PRIMARY KEY (run_id, kind, item_key)
);

CREATE TABLE byo_mcp_connection (
    user_id text NOT NULL REFERENCES "User"(id) ON UPDATE CASCADE ON DELETE CASCADE,
    client_name text NOT NULL CHECK (length(client_name) BETWEEN 1 AND 128),
    connected_at timestamptz NOT NULL,
    PRIMARY KEY (user_id, client_name)
);
