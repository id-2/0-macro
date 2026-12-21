SET LOCAL lock_timeout = '5s';

-- Only the latest upload's progress is retained per run. Raw exports never enter this table.
CREATE TABLE byo_onboarding_chat_export (
    run_id uuid PRIMARY KEY REFERENCES byo_onboarding_run(id) ON DELETE CASCADE,
    id uuid UNIQUE NOT NULL,
    status text NOT NULL DEFAULT 'queued'
        CHECK (status IN ('queued', 'processing', 'complete', 'failed')),
    expires_at timestamptz NOT NULL DEFAULT (clock_timestamp() + interval '15 minutes'),
    processed integer NOT NULL DEFAULT 0 CHECK (processed >= 0),
    total integer CHECK (total >= processed),
    imported integer NOT NULL DEFAULT 0 CHECK (imported >= 0),
    duplicates integer NOT NULL DEFAULT 0 CHECK (duplicates >= 0),
    error_code text,
    CHECK (processed = imported + duplicates),
    CHECK ((status = 'failed') = (error_code IS NOT NULL)),
    CHECK (status <> 'complete' OR (total IS NOT NULL AND processed = total))
);
