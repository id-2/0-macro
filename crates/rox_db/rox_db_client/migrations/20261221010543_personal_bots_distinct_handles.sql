-- Give each owner's live personal bots distinct handles, ignoring case, so the
-- next migration can make that unique. The oldest bot keeps its handle; the
-- others get the first free `-2`, `-3`, ... Running it again changes nothing
-- unless new duplicates appeared.

SET LOCAL lock_timeout = '5s';

DO $$
DECLARE
    duplicate RECORD;
    suffix_number INTEGER;
    renamed TEXT;
BEGIN
    FOR duplicate IN
        SELECT id, owner_user_id, handle
        FROM (
            SELECT
                id,
                owner_user_id,
                handle,
                created_at,
                row_number() OVER (
                    PARTITION BY owner_user_id, lower(handle)
                    ORDER BY created_at, id
                ) AS place
            FROM bots
            WHERE personal AND deleted_at IS NULL
        ) AS ranked
        WHERE place > 1
        ORDER BY created_at, id
    LOOP
        suffix_number := 2;
        LOOP
            -- Handles hold at most 64 characters, the suffix included.
            renamed := left(lower(duplicate.handle), 63 - length(suffix_number::text))
                || '-' || suffix_number;
            EXIT WHEN NOT EXISTS (
                SELECT 1
                FROM bots
                WHERE owner_user_id = duplicate.owner_user_id
                  AND deleted_at IS NULL
                  AND lower(handle) = renamed
            );
            suffix_number := suffix_number + 1;
        END LOOP;

        UPDATE bots
        SET handle = renamed, updated_at = now()
        WHERE id = duplicate.id;
    END LOOP;
END;
$$;
