-- no-transaction
-- A personal bot is an agent a user owns that runs on Rox's built-in runtime.
-- Team agents and agents on any other runtime are standard. `agent_configs.kind`
-- records it; `bots.personal` is a copy, because the owner and the handle that
-- a personal bot must keep unique live on `bots`.
--
-- Two transactions: one that altered both tables would deadlock with queries
-- that join them. If the second fails, migrating again repeats the first.
BEGIN;
SET LOCAL lock_timeout = '5s';

ALTER TABLE bots
    ADD COLUMN IF NOT EXISTS personal BOOLEAN NOT NULL DEFAULT false;

COMMENT ON COLUMN bots.personal IS
    'Copy of agent_configs.kind = ''personal''. False for a bot without an agent configuration.';
COMMIT;

BEGIN;
SET LOCAL lock_timeout = '5s';

-- Who had personal bots before the release that made them one, to be told once
-- what changed. The migration of handles fills it; the agent harness service
-- sends the notices (`scheduling/release_notice.rs`).
CREATE TABLE personal_bot_release_notices (
    user_id TEXT PRIMARY KEY REFERENCES "User" (id) ON DELETE CASCADE ON UPDATE CASCADE,
    -- The bots whose handles repeated: [{"from": "mail", "to": "mail-2"}].
    renamed JSONB NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(renamed) = 'array'),
    sent_at TIMESTAMPTZ
);

CREATE INDEX personal_bot_release_notices_unsent_idx
    ON personal_bot_release_notices (user_id) WHERE sent_at IS NULL;

ALTER TABLE agent_configs
    ADD COLUMN kind TEXT NOT NULL DEFAULT 'standard'
        CONSTRAINT agent_configs_kind_valid CHECK (kind IN ('standard', 'personal'));

COMMENT ON COLUMN agent_configs.kind IS
    'personal: owned by a user and run on the built-in runtime. standard: every other agent. Set by the agent_configs_set_kind trigger.';

-- The kind follows from the owner and the runtime, and every writer saves the
-- runtime after the owner in the same transaction. Setting it here also covers
-- the release still running while this one rolls out.
CREATE FUNCTION set_agent_config_kind()
    RETURNS TRIGGER
    LANGUAGE PLPGSQL
    AS
$$
    DECLARE
        is_personal BOOLEAN;
    BEGIN
        SELECT owner_user_id IS NOT NULL AND NEW.harness IN ('in-memory', 'macro-inmem')
        INTO is_personal
        FROM bots
        WHERE id = NEW.bot_id;

        -- Without a bot row the foreign key refuses the write.
        is_personal := COALESCE(is_personal, false);
        NEW.kind := CASE WHEN is_personal THEN 'personal' ELSE 'standard' END;
        UPDATE bots
        SET personal = is_personal
        WHERE id = NEW.bot_id AND personal <> is_personal;
        RETURN NEW;
    END;
$$;

CREATE TRIGGER agent_configs_set_kind
    BEFORE INSERT OR UPDATE OF harness ON agent_configs
    FOR EACH ROW EXECUTE FUNCTION set_agent_config_kind();
COMMIT;
