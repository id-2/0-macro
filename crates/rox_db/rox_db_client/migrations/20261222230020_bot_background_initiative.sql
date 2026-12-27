-- Foreign keys briefly lock the tables they name against writes; give up
-- instead of queueing in front of others.
SET LOCAL lock_timeout = '5s';

-- Whether a personal bot looks for things to propose on its own. A bot without
-- a row doesn't: only its owner turns it on. Unrelated to project initiatives.
CREATE TABLE bot_background_initiative (
    bot_id UUID PRIMARY KEY REFERENCES bots (id) ON DELETE CASCADE,
    enabled BOOLEAN NOT NULL DEFAULT FALSE,
    -- The owner's day it last looked on, taken before it starts: once a day.
    last_day DATE,
    -- What it last posted in its chat, so it doesn't propose it again.
    last_proposal TEXT,
    last_proposed_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT bot_background_initiative_proposal CHECK (
        (last_proposal IS NULL) = (last_proposed_at IS NULL)
    )
);
