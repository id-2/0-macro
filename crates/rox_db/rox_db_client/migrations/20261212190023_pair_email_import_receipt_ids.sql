SET LOCAL lock_timeout = '1s';
SET LOCAL statement_timeout = '15s';

-- A receipt stores both immutable projection IDs or neither. Existing import
-- writers already set both in one statement; retries retain the complete pair.
-- NOT VALID avoids scanning historical receipts while this DDL lock is held.
ALTER TABLE email_import_items
    ADD CONSTRAINT email_import_items_projection_ids_paired
    CHECK ((message_id IS NULL) = (thread_id IS NULL)) NOT VALID;
