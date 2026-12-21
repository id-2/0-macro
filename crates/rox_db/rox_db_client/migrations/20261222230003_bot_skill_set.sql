-- The foreign key briefly locks `bots` against writes; give up instead of queueing behind a long query.
SET LOCAL lock_timeout = '5s';

-- Which skills a user's bot may use. A row turns one skill on or off for one bot; a skill with no row
-- works for the bot as it does for its owner.
--
-- `skill_id` is a skill document, a built-in skill or an extension package's skill, so it references no
-- table; a row left by a deleted skill matches nothing. Rows go with the bot: deleting it only marks
-- `bots.deleted_at`, so its cleanup deletes them, and the cascade covers a bot row that is really removed.
CREATE TABLE bot_skill_set (
    bot_id     UUID        NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
    skill_id   UUID        NOT NULL,
    enabled    BOOLEAN     NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (bot_id, skill_id)
);
