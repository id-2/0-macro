-- Both tables are locked briefly; give up instead of queueing in front of
-- other queries.
SET LOCAL lock_timeout = '5s';

-- The document block a Knowledge Base record quotes. The object names the
-- block wherever it lives, so the record's link follows a moved block. A
-- record outlives its source: deleting the source only clears the link.
ALTER TABLE kb_record_meta
    ADD COLUMN source_object_id UUID;

ALTER TABLE kb_record_meta
    ADD CONSTRAINT kb_record_meta_source_object_id_fkey
    FOREIGN KEY (source_object_id) REFERENCES document_object (id)
    ON DELETE SET NULL
    NOT VALID;
