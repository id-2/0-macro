-- no-transaction

-- Deduplication and catch-up cursors look up earlier jobs of one source in
-- one mailbox. If interrupted, drop any INVALID index concurrently before
-- retrying this migration.
CREATE INDEX CONCURRENTLY email_import_jobs_source
    ON email_import_jobs (target_link_id, source_key) WHERE source_key IS NOT NULL;
