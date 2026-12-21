-- no-transaction
-- A bot's routines, for pausing, listing and deleting them with it. Built
-- CONCURRENTLY so routines keep saving and running. IF NOT EXISTS does not
-- repair an INVALID index left by an interrupted build: if `SELECT indisvalid
-- FROM pg_index WHERE indexrelid = to_regclass('scheduled_action_bot_idx')` is
-- false, run `DROP INDEX CONCURRENTLY scheduled_action_bot_idx` first.
CREATE INDEX CONCURRENTLY IF NOT EXISTS scheduled_action_bot_idx
    ON scheduled_action (bot_id)
    WHERE bot_id IS NOT NULL;
