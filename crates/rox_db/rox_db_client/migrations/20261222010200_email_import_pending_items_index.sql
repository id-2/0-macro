-- no-transaction

-- The final receipt must not scan all completed occurrences. If interrupted,
-- drop any INVALID index concurrently before retrying this migration.
CREATE INDEX CONCURRENTLY email_import_items_pending_by_job
    ON email_import_items (job_id) WHERE state = 'pending';
