-- Pausing and deleting a personal bot. Owned by crates/ai/cloud_agents/bots.

SET LOCAL lock_timeout = '5s';

-- A paused bot answers in its chats and does nothing else. The columns are
-- null while the bot works.
ALTER TABLE bots
    ADD COLUMN paused_at TIMESTAMPTZ,
    ADD COLUMN paused_by TEXT,
    ADD COLUMN paused_by_bot_id UUID,
    ADD CONSTRAINT bots_pause_valid CHECK (
        (paused_at IS NULL) = (paused_by IS NULL)
        AND (paused_by IS NULL OR paused_by IN ('owner', 'program'))
        AND (paused_by_bot_id IS NULL OR paused_by = 'program')
    );

COMMENT ON COLUMN bots.paused_by IS
    'Who paused the bot: its owner, or a program with the owner''s access.';
COMMENT ON COLUMN bots.paused_by_bot_id IS
    'The agent whose program paused the bot, when its credential says which.';

-- Bots whose owner deleted them. `bots.deleted_at` is set in the same
-- transaction, which stops the bot at once; what it kept elsewhere is removed
-- after, and a row without `finished_at` is a deletion still under way.
CREATE TABLE bot_deletions (
    bot_id      UUID        PRIMARY KEY REFERENCES bots (id) ON DELETE CASCADE,
    -- `bots.owner_user_id` as it was, which references no table either.
    user_id     TEXT        NOT NULL,
    started_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    finished_at TIMESTAMPTZ
);

CREATE INDEX bot_deletions_unfinished ON bot_deletions (started_at)
    WHERE finished_at IS NULL;
