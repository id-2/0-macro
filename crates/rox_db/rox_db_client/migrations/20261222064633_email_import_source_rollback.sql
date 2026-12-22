SET LOCAL lock_timeout = '1s';
SET LOCAL statement_timeout = '15s';

-- A source-keyed job may skip occurrences an earlier job of the same source
-- imported, and a finished job may be rolled back. Every new column is
-- nullable or has a constant default, so no existing row is rewritten.
ALTER TABLE email_import_jobs ADD COLUMN source_key TEXT;
ALTER TABLE email_import_items
    ADD COLUMN duplicate BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN rollback TEXT;

-- NOT VALID avoids scanning historical rows while this DDL lock is held;
-- the next migration validates every constraint.
ALTER TABLE email_import_jobs
    ADD CONSTRAINT email_import_jobs_source_key_check
    CHECK (source_key IS NULL OR length(source_key) BETWEEN 1 AND 128) NOT VALID;
ALTER TABLE email_import_items
    ADD CONSTRAINT email_import_items_rollback_check
    CHECK (rollback IS NULL OR rollback IN ('removed','kept_changed','kept_duplicate','already_deleted')) NOT VALID;
ALTER TABLE email_import_jobs DROP CONSTRAINT email_import_jobs_state_check;
ALTER TABLE email_import_jobs
    ADD CONSTRAINT email_import_jobs_state_check
    CHECK (state IN ('planned','running','paused','completed','cancelled','rolled_back')) NOT VALID;

COMMENT ON COLUMN email_import_jobs.source_key IS 'Opaque source account identity; jobs of one source share occurrence keys';
COMMENT ON COLUMN email_import_items.duplicate IS 'An earlier job of the same source created this message; this job created nothing';
COMMENT ON COLUMN email_import_items.rollback IS 'Rollback outcome of an imported occurrence; removed messages may be imported again';
