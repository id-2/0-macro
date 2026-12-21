-- Who has been given their default personal bot. The row outlives the bot, so a
-- bot its owner deleted is never created again. Owned by
-- crates/ai/cloud_agents/bots.

SET LOCAL lock_timeout = '5s';

CREATE TABLE default_bots (
    user_id TEXT PRIMARY KEY REFERENCES "User" (id) ON DELETE CASCADE,
    -- Null when the user already had personal bots and got no new one.
    bot_id UUID UNIQUE REFERENCES bots (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- When every personal bot the user had got its pinned direct chat. Null
    -- while that is unfinished; a later request finishes it.
    completed_at TIMESTAMPTZ
);
