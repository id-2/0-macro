-- A personal bot is an agent a user owns that runs on Rox's built-in runtime.
-- Team agents and agents on any other runtime are standard. `agent_configs.kind`
-- records it; `bots.personal` is a copy, because the owner and the handle that
-- a personal bot must keep unique live on `bots`.

SET LOCAL lock_timeout = '5s';

ALTER TABLE agent_configs
    ADD COLUMN kind TEXT NOT NULL DEFAULT 'standard'
        CONSTRAINT agent_configs_kind_valid CHECK (kind IN ('standard', 'personal'));

ALTER TABLE bots
    ADD COLUMN personal BOOLEAN NOT NULL DEFAULT false;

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

-- Existing agents get their kind from the same trigger.
UPDATE agent_configs
SET harness = harness
WHERE harness IN ('in-memory', 'macro-inmem');

COMMENT ON COLUMN agent_configs.kind IS
    'personal: owned by a user and run on the built-in runtime. standard: every other agent. Set by the agent_configs_set_kind trigger.';
COMMENT ON COLUMN bots.personal IS
    'Copy of agent_configs.kind = ''personal''. False for a bot without an agent configuration.';
