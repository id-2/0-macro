-- Changes to a user's personal bots that a program asked for and only the user
-- may apply. Owned by crates/ai/cloud_agents/bots.

SET LOCAL lock_timeout = '5s';

CREATE TABLE bot_change_proposals (
    id             UUID        PRIMARY KEY,
    user_id        TEXT        NOT NULL REFERENCES "User" (id) ON DELETE CASCADE,
    -- The bot to change. Null for a new bot until it is created. Deleting a bot
    -- only marks its row, so its deletion removes these rows itself.
    bot_id         UUID        REFERENCES bots (id) ON DELETE CASCADE,
    -- The agent whose program asked, when its credential says which. Built-in
    -- agents have no bots row, so this references no table.
    proposed_by    UUID,
    change         JSONB       NOT NULL,
    -- What the change replaces, as it was when it was proposed.
    previous       JSONB,
    -- The name of the skill, routine or channel the change is about.
    subject        TEXT,
    -- The version of what the change edits; it applies only while that stands.
    object_version TEXT,
    status         TEXT        NOT NULL DEFAULT 'pending'
        CONSTRAINT bot_change_proposals_status_valid
            CHECK (status IN ('pending', 'applied', 'rejected', 'stale')),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at     TIMESTAMPTZ NOT NULL,
    resolved_at    TIMESTAMPTZ,
    CONSTRAINT bot_change_proposals_resolved
        CHECK ((status = 'pending') = (resolved_at IS NULL))
);

-- Asking for the same change again renews the waiting proposal.
CREATE UNIQUE INDEX bot_change_proposals_pending
    ON bot_change_proposals (
        user_id,
        COALESCE(bot_id, '00000000-0000-0000-0000-000000000000'::uuid),
        md5(change::text)
    )
    WHERE status = 'pending';

CREATE INDEX bot_change_proposals_bot_id_idx ON bot_change_proposals (bot_id);
