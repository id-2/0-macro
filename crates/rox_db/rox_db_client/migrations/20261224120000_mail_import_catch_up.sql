SET LOCAL lock_timeout = '1s';
SET LOCAL statement_timeout = '15s';

-- The source a snapshot came from, kept beside the frozen manifest so a
-- service that predates catch-up still reads every manifest.
ALTER TABLE email_import_jobs
    ADD COLUMN source jsonb,
    ADD COLUMN rolled_back_at timestamptz;

-- An occurrence that an earlier job delivered keeps that job's message IDs.
-- Only the creating row, with already_present false, may remove the message.
ALTER TABLE email_import_items
    ADD COLUMN already_present boolean NOT NULL DEFAULT false,
    ADD COLUMN rollback text;

ALTER TABLE email_import_items
    ADD CONSTRAINT email_import_items_rollback_check CHECK (
        rollback IS NULL
        OR (rollback IN ('removed', 'kept') AND state = 'imported' AND NOT already_present)
    ) NOT VALID;
