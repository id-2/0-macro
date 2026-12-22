SET LOCAL lock_timeout = '1s';
SET LOCAL statement_timeout = '15s';

-- Retain the original ISO text: Chrono permits ISO year zero, unlike
-- PostgreSQL's textual timestamp input. Keyed and full reads parse it in Rust.
ALTER TABLE email_import_jobs ADD COLUMN fallback_received_at text;
ALTER TABLE email_import_items ADD COLUMN frozen_entry jsonb;

-- The previous service still inserts the full manifest and an ordered batch
-- of keys. Keep its concurrent writes readable without per-occurrence work.
CREATE FUNCTION email_import_project_legacy_fallback() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    NEW.fallback_received_at := NEW.manifest->>'fallback_received_at';
    RETURN NEW;
END;
$$;

CREATE TRIGGER email_import_legacy_fallback
BEFORE INSERT ON email_import_jobs
FOR EACH ROW WHEN (NEW.fallback_received_at IS NULL)
EXECUTE FUNCTION email_import_project_legacy_fallback();

CREATE FUNCTION email_import_project_legacy_items() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM inserted_import_items WHERE frozen_entry IS NULL) THEN
        RETURN NULL;
    END IF;

    WITH affected_jobs AS MATERIALIZED (
        SELECT DISTINCT job_id FROM inserted_import_items WHERE frozen_entry IS NULL
    ), frozen AS MATERIALIZED (
        SELECT j.id AS job_id, entry.value, entry.ordinal
        FROM affected_jobs a JOIN email_import_jobs j ON j.id = a.job_id
        CROSS JOIN LATERAL jsonb_array_elements(j.manifest->'entries') WITH ORDINALITY AS entry(value, ordinal)
    )
    UPDATE email_import_items i SET frozen_entry = f.value
    FROM inserted_import_items n JOIN frozen f ON f.job_id = n.job_id AND f.ordinal = n.ordinal
    WHERE i.job_id = n.job_id AND i.key = n.key AND n.frozen_entry IS NULL
        AND f.value->>'key' = n.key;
    RETURN NULL;
END;
$$;

CREATE TRIGGER email_import_legacy_items
AFTER INSERT ON email_import_items REFERENCING NEW TABLE AS inserted_import_items
FOR EACH STATEMENT EXECUTE FUNCTION email_import_project_legacy_items();
