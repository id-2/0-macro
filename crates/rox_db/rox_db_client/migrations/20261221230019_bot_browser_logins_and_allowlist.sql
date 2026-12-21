-- Foreign keys briefly lock the tables they name against writes; give up
-- instead of queueing in front of others.
SET LOCAL lock_timeout = '5s';

-- Where a personal bot's browser may go, and what it is signed in to. New
-- tables only, owned by crates/ai/cloud_agents/bots. Bots are soft-deleted, so
-- deleting one removes its rows explicitly; the cascades cover hard deletes.

-- Goes up when a site is removed or a login is revoked. A browser remembers the
-- revision it was opened at and stops once it moved on. A bot without a row is
-- at 0. Every change to the tables below holds the bot's row until it commits.
CREATE TABLE bot_browser_access (
    bot_id UUID PRIMARY KEY REFERENCES bots (id) ON DELETE CASCADE,
    revision BIGINT NOT NULL DEFAULT 0
);

-- The sites the owner lets the bot visit. A site is a domain name and stands
-- for everything under it.
CREATE TABLE bot_browser_sites (
    bot_id UUID NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
    site TEXT NOT NULL,
    -- Who added it.
    user_id TEXT NOT NULL,
    added_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (bot_id, site)
);

-- The bot's logins: cookies and site storage in a `rox_kms` envelope bound to
-- the bot and the site. A login goes with its site.
CREATE TABLE bot_browser_logins (
    bot_id UUID NOT NULL,
    site TEXT NOT NULL,
    ciphertext BYTEA NOT NULL,
    encrypted_data_key BYTEA NOT NULL,
    nonce BYTEA NOT NULL,
    kms_key_id TEXT NOT NULL,
    encryption_version SMALLINT NOT NULL,
    saved_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (bot_id, site),
    FOREIGN KEY (bot_id, site) REFERENCES bot_browser_sites (bot_id, site) ON DELETE CASCADE
);

-- When the owner last had a browser's screen open. The id is the browser
-- runtime's.
CREATE TABLE bot_browser_presence (
    bot_id UUID NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
    browser_session_id TEXT NOT NULL,
    seen_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (bot_id, browser_session_id)
);
