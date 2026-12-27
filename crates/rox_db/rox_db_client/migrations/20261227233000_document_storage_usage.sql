-- Stored document uploads counted into storage_accounts.used_bytes.
SET LOCAL lock_timeout = '3s';

CREATE TABLE document_storage_usage (
    document_id TEXT NOT NULL REFERENCES "Document" (id) ON DELETE CASCADE,
    -- Which sequence version_id comes from: "DocumentInstance" or "DocumentBom".
    version_kind TEXT NOT NULL CHECK (version_kind IN ('instance', 'bom')),
    version_id BIGINT NOT NULL,
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    size_bytes BIGINT NOT NULL CHECK (size_bytes >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (document_id, version_kind, version_id)
);

CREATE INDEX document_storage_usage_account_idx
    ON document_storage_usage (account_id) INCLUDE (size_bytes);

-- Documents are deleted for good from several places, each by a cascade. The
-- counter follows this table's rows, so no path can forget to give bytes back.
CREATE FUNCTION document_storage_usage_apply() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    change RECORD;
BEGIN
    -- One transition table exists per event, so each has its own query. Rows
    -- are applied in account order: two statements lock accounts the same way.
    IF TG_OP = 'INSERT' THEN
        FOR change IN
            SELECT account_id, SUM(size_bytes)::BIGINT AS delta
            FROM new_rows GROUP BY account_id ORDER BY account_id
        LOOP
            PERFORM document_storage_usage_add(change.account_id, change.delta);
        END LOOP;
    ELSIF TG_OP = 'DELETE' THEN
        FOR change IN
            SELECT account_id, -SUM(size_bytes)::BIGINT AS delta
            FROM old_rows GROUP BY account_id ORDER BY account_id
        LOOP
            PERFORM document_storage_usage_add(change.account_id, change.delta);
        END LOOP;
    ELSE
        FOR change IN
            SELECT account_id, SUM(bytes)::BIGINT AS delta
            FROM (
                SELECT account_id, size_bytes AS bytes FROM new_rows
                UNION ALL
                SELECT account_id, -size_bytes FROM old_rows
            ) AS rows
            GROUP BY account_id ORDER BY account_id
        LOOP
            PERFORM document_storage_usage_add(change.account_id, change.delta);
        END LOOP;
    END IF;
    RETURN NULL;
END;
$$;

CREATE FUNCTION document_storage_usage_add(counted_account UUID, delta BIGINT)
RETURNS void LANGUAGE sql AS $$
    UPDATE storage_accounts
    -- Never below zero: a drifted counter must not block a deletion.
    SET used_bytes = GREATEST(used_bytes + delta, 0),
        version = version + 1,
        updated_at = now()
    WHERE owner_kind = 'account' AND owner_id = counted_account AND delta <> 0;
$$;

CREATE TRIGGER document_storage_usage_inserted
    AFTER INSERT ON document_storage_usage
    REFERENCING NEW TABLE AS new_rows
    FOR EACH STATEMENT EXECUTE FUNCTION document_storage_usage_apply();

CREATE TRIGGER document_storage_usage_updated
    AFTER UPDATE ON document_storage_usage
    REFERENCING OLD TABLE AS old_rows NEW TABLE AS new_rows
    FOR EACH STATEMENT EXECUTE FUNCTION document_storage_usage_apply();

CREATE TRIGGER document_storage_usage_deleted
    AFTER DELETE ON document_storage_usage
    REFERENCING OLD TABLE AS old_rows
    FOR EACH STATEMENT EXECUTE FUNCTION document_storage_usage_apply();

-- Last, so the lock on storage_accounts is short. FALSE for the accounts that
-- exist now: their earlier uploads were never counted, so used_bytes is only a
-- lower bound until they are recounted.
ALTER TABLE storage_accounts
    ADD COLUMN usage_complete BOOLEAN NOT NULL DEFAULT FALSE;

-- An account's row can come long after its first upload. It then starts from
-- what was counted, and is exact only if no document was missed.
CREATE FUNCTION storage_account_starting_usage() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    NEW.used_bytes := NEW.used_bytes + COALESCE((
        SELECT SUM(size_bytes) FROM document_storage_usage
        WHERE account_id = NEW.owner_id
    ), 0)::BIGINT;
    NEW.usage_complete := NOT EXISTS (
        SELECT 1
        FROM account_user_links l
        JOIN "Document" d ON d.owner = l.user_profile_id
        WHERE l.account_id = NEW.owner_id
          AND NOT EXISTS (
              SELECT 1 FROM document_storage_usage u WHERE u.document_id = d.id
          )
          AND NOT EXISTS (
              SELECT 1 FROM storage_object_providers p WHERE p.object_id = d.id
          )
    );
    RETURN NEW;
END;
$$;

CREATE TRIGGER storage_account_starting_usage
    BEFORE INSERT ON storage_accounts
    FOR EACH ROW WHEN (NEW.owner_kind = 'account')
    EXECUTE FUNCTION storage_account_starting_usage();
