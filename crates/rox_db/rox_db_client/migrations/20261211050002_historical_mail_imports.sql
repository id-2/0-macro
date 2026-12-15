SET LOCAL lock_timeout = '1s';
SET LOCAL statement_timeout = '15s';

-- Historical mail is an email-owned archive, not a live inbound projection.
-- All tables are new and empty; no existing email rows are rewritten.
CREATE TABLE email_import_jobs (
    id UUID PRIMARY KEY,
    owner_id TEXT NOT NULL,
    target_link_id UUID NOT NULL REFERENCES email_links(id) ON DELETE CASCADE,
    manifest JSONB NOT NULL CHECK (jsonb_typeof(manifest) = 'object'),
    state TEXT NOT NULL DEFAULT 'planned'
        CHECK (state IN ('planned','running','paused','completed','cancelled')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX email_import_jobs_owner_page ON email_import_jobs(owner_id,created_at DESC,id DESC);
CREATE INDEX email_import_jobs_target ON email_import_jobs(target_link_id);

CREATE TABLE email_import_items (
    job_id UUID NOT NULL REFERENCES email_import_jobs(id) ON DELETE CASCADE,
    key TEXT NOT NULL CHECK (length(key) BETWEEN 1 AND 128),
    ordinal INTEGER NOT NULL CHECK (ordinal BETWEEN 1 AND 1000),
    state TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending','imported','failed')),
    -- Deliberately no FK: these immutable receipts survive user deletion of a
    -- message or thread. A retry returns the tombstone; it cannot resurrect mail.
    message_id UUID,
    thread_id UUID,
    error TEXT CHECK (error IS NULL OR length(error) <= 64),
    PRIMARY KEY (job_id,key),
    UNIQUE (job_id,ordinal),
    CHECK ((state = 'imported') = (message_id IS NOT NULL AND thread_id IS NOT NULL))
);

CREATE TABLE email_message_source_blobs (
    message_id UUID PRIMARY KEY REFERENCES email_messages(id) ON DELETE CASCADE,
    object_key TEXT NOT NULL,
    sha256 TEXT NOT NULL CHECK (sha256 ~ '^[0-9a-f]{64}$'),
    size_bytes BIGINT NOT NULL CHECK (size_bytes > 0 AND size_bytes <= 33554432),
    -- The deletion cascade may remove attachment rows before this row. Keep
    -- their immutable object identities so deletion can enqueue every byte.
    attachment_object_keys TEXT[] NOT NULL DEFAULT '{}' CHECK (
        cardinality(attachment_object_keys) <= 1024 AND array_position(attachment_object_keys,NULL) IS NULL
    ),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX email_message_source_blob_object ON email_message_source_blobs(object_key);

-- Successful imports remove staging reservations. Only unfinished uploads and
-- deleted messages belong in the due cleanup queue; live archives must not
-- turn every worker poll into a scan of every imported object.
CREATE FUNCTION email_enqueue_deleted_import_objects() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO email_draft_object_cleanup (object_key,available_at)
    SELECT DISTINCT object_key,now() + interval '1 hour'
    FROM unnest(ARRAY[OLD.object_key] || OLD.attachment_object_keys) AS object_key
    ORDER BY object_key
    ON CONFLICT (object_key) DO UPDATE SET
        available_at = GREATEST(email_draft_object_cleanup.available_at,EXCLUDED.available_at);
    RETURN OLD;
END;
$$;
CREATE TRIGGER email_deleted_import_object_cleanup
AFTER DELETE ON email_message_source_blobs
FOR EACH ROW EXECUTE FUNCTION email_enqueue_deleted_import_objects();

COMMENT ON TABLE email_import_jobs IS 'Owner-only frozen historical mail manifests; no live-mail effects';
COMMENT ON TABLE email_import_items IS 'Immutable per-occurrence receipts; source folders and flags remain in the job manifest';
COMMENT ON TABLE email_message_source_blobs IS 'Exact original MIME protected by normal message authorization and deferred object cleanup';
