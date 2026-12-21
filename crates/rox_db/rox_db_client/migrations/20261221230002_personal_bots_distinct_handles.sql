-- Give each owner's live personal bots distinct handles, ignoring case, and keep
-- them so. The oldest bot keeps its handle; the others get the first free `-2`,
-- `-3`, ... Running it again changes nothing unless new duplicates appeared.
--
-- One transaction that holds off writes of `bots`, never reads: a duplicate the
-- running release saved in between would fail the index and stop the rollout. The
-- table is small enough for that to take a moment. From here on that release is
-- refused a personal bot with a handle its owner uses.

SET LOCAL lock_timeout = '5s';

LOCK TABLE bots IN SHARE ROW EXCLUSIVE MODE;

DO $$
#variable_conflict use_variable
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

        INSERT INTO personal_bot_release_notices (user_id, renamed)
        SELECT id, jsonb_build_array(jsonb_build_object('from', duplicate.handle, 'to', renamed))
        FROM "User"
        WHERE id = duplicate.owner_user_id
        ON CONFLICT (user_id) DO UPDATE
        SET renamed = personal_bot_release_notices.renamed || EXCLUDED.renamed;
    END LOOP;
END;
$$;

-- Bots without an agent and agents on other runtimes may repeat a handle.
CREATE UNIQUE INDEX IF NOT EXISTS bots_personal_handle_idx
    ON bots (owner_user_id, lower(handle))
    WHERE personal AND deleted_at IS NULL;

INSERT INTO personal_bot_release_notices (user_id)
SELECT DISTINCT bot.owner_user_id
FROM bots AS bot
JOIN "User" AS owner ON owner.id = bot.owner_user_id
WHERE bot.personal AND bot.deleted_at IS NULL
ON CONFLICT (user_id) DO NOTHING;
