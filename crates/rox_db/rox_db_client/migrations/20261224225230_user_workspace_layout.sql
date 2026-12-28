-- The foreign key to "User" briefly locks it against writes; give up instead
-- of queueing in front of others.
SET LOCAL lock_timeout = '5s';

-- A person's named workspace layouts: the tabs they had open and how each
-- tab's panes tile, to restore on another device. The app validates and
-- bounds state; its URLs are app-relative and grant no access.
CREATE TABLE user_workspace_layout (
    user_id TEXT NOT NULL REFERENCES "User"(id) ON DELETE CASCADE,
    -- Picked by the client, so a retried save stores one layout.
    id UUID NOT NULL,
    name TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 100),
    state JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, id)
);
-- One layout per name for each person, ignoring case.
CREATE UNIQUE INDEX user_workspace_layout_name
    ON user_workspace_layout(user_id, lower(name));
