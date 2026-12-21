SET LOCAL lock_timeout = '1s';
SET LOCAL statement_timeout = '15s';

-- Validate separately so the scan holds only SHARE UPDATE EXCLUSIVE, allowing
-- concurrent receipt reads and writes after the earlier constraint was added.
ALTER TABLE email_import_items
    VALIDATE CONSTRAINT email_import_items_projection_ids_paired;
