-- no-transaction
-- Sums what a user's bots spent in the background since a time, read before
-- each background run. Partial: only background bot work is summed.
-- Built CONCURRENTLY so completions keep writing. IF NOT EXISTS does not
-- repair an INVALID index left by an interrupted build: check `SELECT
-- indisvalid FROM pg_index WHERE indexrelid =
-- to_regclass('ai_usage_bot_background_user_created_idx')`, and if false run
-- `DROP INDEX CONCURRENTLY ai_usage_bot_background_user_created_idx` before
-- retrying.
CREATE INDEX CONCURRENTLY IF NOT EXISTS ai_usage_bot_background_user_created_idx
    ON ai_usage (user_id, created_at)
    WHERE feature = 'bot_background';
