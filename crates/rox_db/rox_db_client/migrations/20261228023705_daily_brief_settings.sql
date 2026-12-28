-- The foreign key to "User" briefly locks it against writes; give up instead
-- of queueing in front of others.
SET LOCAL lock_timeout = '5s';

-- When a person's daily brief opens by itself and which sources it leaves out.
-- A person without a row has the defaults below, which are the app's too. The
-- app validates and bounds hidden_sources.
CREATE TABLE daily_brief_settings (
    user_id TEXT PRIMARY KEY REFERENCES "User"(id) ON DELETE CASCADE,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    -- Minutes after midnight in the person's own time zone.
    show_at SMALLINT NOT NULL DEFAULT 540 CHECK (show_at >= 0 AND show_at < 1440),
    hidden_sources TEXT[] NOT NULL DEFAULT '{}',
    -- The last day it opened, in the time zone the person was in.
    last_shown_on DATE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
