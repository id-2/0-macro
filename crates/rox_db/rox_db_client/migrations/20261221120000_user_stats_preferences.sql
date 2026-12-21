-- 0-macro Postgres migration: public leaderboard visibility preference (default: 'public')
-- and non-PII telemetry columns for stats.rox.one.

SET LOCAL lock_timeout = '5s';

CREATE TABLE IF NOT EXISTS user_stats_preferences (
    user_id TEXT PRIMARY KEY REFERENCES "User"("id") ON DELETE CASCADE,
    leaderboard_visibility TEXT NOT NULL DEFAULT 'public'
        CHECK (leaderboard_visibility IN ('public', 'masked')),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

COMMENT ON TABLE user_stats_preferences IS
    'Per-user visibility setting for stats.rox.one. Absent row defaults to public (all usernames shown by default). Admins always see real usernames.';

CREATE INDEX IF NOT EXISTS user_stats_preferences_visibility_idx
    ON user_stats_preferences (leaderboard_visibility);

ALTER TABLE ai_usage ADD COLUMN IF NOT EXISTS surface TEXT;
ALTER TABLE ai_usage ADD COLUMN IF NOT EXISTS turn_index INTEGER;
ALTER TABLE ai_usage ADD COLUMN IF NOT EXISTS user_prompt_tokens INTEGER;
ALTER TABLE ai_usage ADD COLUMN IF NOT EXISTS context_input_tokens INTEGER;
ALTER TABLE ai_usage ADD COLUMN IF NOT EXISTS cache_read_tokens BIGINT;
ALTER TABLE ai_usage ADD COLUMN IF NOT EXISTS cache_write_5m_tokens BIGINT;
ALTER TABLE ai_usage ADD COLUMN IF NOT EXISTS cache_write_1h_tokens BIGINT;
ALTER TABLE ai_usage ADD COLUMN IF NOT EXISTS reasoning_tokens BIGINT;
ALTER TABLE ai_usage ADD COLUMN IF NOT EXISTS tool_calls_count INTEGER;
ALTER TABLE ai_usage ADD COLUMN IF NOT EXISTS tool_names TEXT[];
ALTER TABLE ai_usage ADD COLUMN IF NOT EXISTS skill_names TEXT[];
ALTER TABLE ai_usage ADD COLUMN IF NOT EXISTS ttft_ms INTEGER;
ALTER TABLE ai_usage ADD COLUMN IF NOT EXISTS duration_ms INTEGER;
ALTER TABLE ai_usage ADD COLUMN IF NOT EXISTS provider_actual TEXT;
