-- The foreign keys to "User" briefly lock it against writes; give up instead
-- of queueing in front of others.
SET LOCAL lock_timeout = '5s';

-- What a person's configurable Home widgets show, and what they let Rox
-- remember. Holds only what they chose; the app fills in the rest and
-- validates it. Separate from home_layout, which says where widgets are and
-- may belong to a team or the installation.
CREATE TABLE home_widget_settings (
    user_id TEXT PRIMARY KEY REFERENCES "User"(id) ON DELETE CASCADE,
    settings JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- What each kind of surface (desktop app, browser, phone) last showed on
-- Home. workspace stays null unless the person lets it be remembered.
CREATE TABLE home_widget_surface (
    user_id TEXT NOT NULL REFERENCES "User"(id) ON DELETE CASCADE,
    surface TEXT NOT NULL,
    widgets JSONB NOT NULL,
    workspace JSONB,
    seen_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, surface)
);

-- How often a person used each action of a widget on a day. Rows exist only
-- for those who let it be remembered. A person's report deletes their rows
-- older than 30 days; the rows of someone who never returns stay, unread.
CREATE TABLE home_widget_action (
    user_id TEXT NOT NULL REFERENCES "User"(id) ON DELETE CASCADE,
    widget_id TEXT NOT NULL,
    action TEXT NOT NULL,
    day DATE NOT NULL,
    uses INTEGER NOT NULL,
    PRIMARY KEY (user_id, widget_id, action, day)
);
