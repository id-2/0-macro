-- no-transaction
-- Sums one bot's spend by day and by automation over a time window. Partial:
-- most usage is no user-owned bot's.
-- Built CONCURRENTLY so completions keep writing. IF NOT EXISTS does not
-- repair an INVALID index left by an interrupted build: check `SELECT
-- indisvalid FROM pg_index WHERE indexrelid =
-- to_regclass('ai_usage_bot_created_idx')`, and if false run
-- `DROP INDEX CONCURRENTLY ai_usage_bot_created_idx` before
-- retrying.
CREATE INDEX CONCURRENTLY IF NOT EXISTS ai_usage_bot_created_idx
    ON ai_usage (bot_id, created_at)
    WHERE bot_id IS NOT NULL;
