-- no-transaction

-- Catch-up looks up each occurrence key across earlier jobs. If interrupted,
-- drop any INVALID index concurrently before retrying this migration.
CREATE INDEX CONCURRENTLY email_import_items_delivered_key
    ON email_import_items (key) WHERE state = 'imported' AND NOT already_present;
