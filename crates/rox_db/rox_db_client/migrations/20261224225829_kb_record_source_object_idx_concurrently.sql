-- no-transaction
-- Finds the records that quote a block when the block is deleted. Built
-- CONCURRENTLY so records keep saving. IF NOT EXISTS does not repair an
-- INVALID index left by an interrupted build: if `SELECT indisvalid FROM
-- pg_index WHERE indexrelid =
-- to_regclass('kb_record_meta_source_object_id_idx')` is false, run `DROP
-- INDEX CONCURRENTLY kb_record_meta_source_object_id_idx` before retrying.
CREATE INDEX CONCURRENTLY IF NOT EXISTS kb_record_meta_source_object_id_idx
    ON kb_record_meta (source_object_id)
    WHERE source_object_id IS NOT NULL;
