-- The foreign keys briefly lock `bots` and "User" against writes; give up instead of queueing behind a long query.
SET LOCAL lock_timeout = '5s';

-- The catalog template a user's bot was made from. The digests are of the template's parts as the owner last
-- received or decided on them: a part of the bot whose digest differs was changed by its owner, so an update never
-- replaces it unasked, and an automation listed here that the bot no longer has was deleted and is not offered again.
--
-- A row goes with its bot. Deleting a bot only marks `bots.deleted_at`; the next listing of the owner's template
-- bots removes its row, and the cascade covers a bot row that is really removed.
CREATE TABLE bot_template_origin (
    bot_id              UUID        PRIMARY KEY REFERENCES bots (id) ON DELETE CASCADE,
    user_id             TEXT        NOT NULL REFERENCES "User" (id) ON DELETE CASCADE,
    -- The extension operation that created the bot. The bot's automation ids derive from it.
    operation_id        UUID        NOT NULL UNIQUE,
    template_id         TEXT        NOT NULL,
    template_version    TEXT        NOT NULL,
    -- The parts were written in this language and time zone; an update is written in the same ones.
    locale              TEXT        NOT NULL CHECK (locale IN ('en', 'ru')),
    timezone            TEXT        NOT NULL,
    instructions_digest TEXT        NOT NULL CHECK (length(instructions_digest) = 64),
    skills_digest       TEXT        NOT NULL CHECK (length(skills_digest) = 64),
    -- Automation id in the template to digest.
    automation_digests  JSONB       NOT NULL CHECK (jsonb_typeof(automation_digests) = 'object'),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- The owner's template bots, oldest first.
CREATE INDEX bot_template_origin_user ON bot_template_origin (user_id, created_at);
