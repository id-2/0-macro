-- no-transaction
-- Keep DO as the only statement: each batch commits on its own. Existing agents
-- get their kind from the trigger the previous migration added. Running it again
-- changes nothing.
--
-- It takes only agents nobody is saving and never waits while it holds one:
-- saves lock the two rows in either order, so waiting would deadlock with them.
DO $$
DECLARE
    batch UUID[];
BEGIN
    LOOP
        SELECT array_agg(bot_id) INTO batch
        FROM (
            SELECT config.bot_id
            FROM agent_configs AS config
            JOIN bots AS bot ON bot.id = config.bot_id
            WHERE bot.owner_user_id IS NOT NULL
              AND config.harness IN ('in-memory', 'macro-inmem')
              AND config.kind = 'standard'
            LIMIT 500
            FOR UPDATE SKIP LOCKED
        ) AS free;

        UPDATE agent_configs SET harness = harness WHERE bot_id = ANY(batch);
        COMMIT;

        IF batch IS NULL THEN
            EXIT WHEN NOT EXISTS (
                SELECT 1
                FROM agent_configs AS config
                JOIN bots AS bot ON bot.id = config.bot_id
                WHERE bot.owner_user_id IS NOT NULL
                  AND config.harness IN ('in-memory', 'macro-inmem')
                  AND config.kind = 'standard'
            );
            -- The rest are being saved.
            PERFORM pg_sleep(0.05);
        END IF;
    END LOOP;
END;
$$;
