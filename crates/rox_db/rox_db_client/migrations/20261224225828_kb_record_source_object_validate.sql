-- Its own file, so the scan does not run under the lock that added the key.
-- Give up instead of queueing behind other schema changes.
SET LOCAL lock_timeout = '5s';

ALTER TABLE kb_record_meta
    VALIDATE CONSTRAINT kb_record_meta_source_object_id_fkey;
