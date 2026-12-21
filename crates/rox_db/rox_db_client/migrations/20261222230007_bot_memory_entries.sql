-- Foreign keys briefly lock the tables they name against writes; give up
-- instead of queueing in front of others.
SET LOCAL lock_timeout = '5s';

-- What a user's own agent remembers, one row per entry. Bots are soft-deleted, so
-- deleting an agent removes its rows explicitly; the cascades cover hard deletes.
CREATE TABLE bot_memory_entries (
    id UUID PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES "User"(id) ON DELETE CASCADE,
    bot_id UUID NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    content TEXT NOT NULL CHECK (content <> ''),
    -- The agent session whose turn wrote the entry. Provenance only, so it
    -- outlives the session and carries no foreign key.
    source_session_id UUID,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX bot_memory_entries_bot_id_idx ON bot_memory_entries (bot_id, id);
CREATE INDEX bot_memory_entries_user_id_idx ON bot_memory_entries (user_id);
