-- A routine whose only work is an Ask AI step run by its owner's personal bot
-- belongs to that bot. `enabled` stays what the owner chose; everything else
-- that keeps such a routine from running is a reason of its own, set and
-- cleared by whatever caused it, so lifting one never undoes another or the
-- owner's choice.
--
-- `bot_id` is a plain pointer: deleting a bot keeps its row, and deletes its
-- routines through the routine service, which also removes their grants.
-- Constant defaults: no rewrite. The checks are added NOT VALID so no scan
-- runs under the lock; the next migration validates them.
SET LOCAL lock_timeout = '5s';

ALTER TABLE scheduled_action
    ADD COLUMN bot_id UUID,
    ADD COLUMN bot_priority TEXT NOT NULL DEFAULT 'normal',
    ADD COLUMN bot_quiet BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN block_reasons TEXT[] NOT NULL DEFAULT '{}',
    ADD COLUMN consecutive_failures INTEGER NOT NULL DEFAULT 0,
    ADD CONSTRAINT scheduled_action_bot_priority_valid
        CHECK (bot_priority IN ('normal', 'important')) NOT VALID,
    ADD CONSTRAINT scheduled_action_block_reasons_valid
        CHECK (block_reasons <@ ARRAY[
            'bot_paused', 'failures', 'daily_limit', 'bot_cap', 'missing_connection',
            'needs_login', 'plan_limit', 'awaiting_dry_run'
        ]::TEXT[]) NOT VALID;

COMMENT ON COLUMN scheduled_action.bot_id IS
    'The personal bot the routine belongs to. NULL for every other routine.';
COMMENT ON COLUMN scheduled_action.bot_priority IS
    'Which of a bot''s routines stop first as its owner''s daily limit runs out.';
COMMENT ON COLUMN scheduled_action.bot_quiet IS
    'Successful runs send no notification.';
COMMENT ON COLUMN scheduled_action.block_reasons IS
    'What keeps the routine from running, apart from its owner''s choice in enabled. It runs only when this is empty.';
COMMENT ON COLUMN scheduled_action.consecutive_failures IS
    'Failed runs since the last success, resume or change of what the routine does.';
