-- no-transaction
-- Finds whether a refusal was already logged this hour, for an agent that
-- keeps retrying many objects. Built CONCURRENTLY so refusals keep being
-- logged. IF NOT EXISTS does not repair an INVALID index left by an
-- interrupted build: if `SELECT indisvalid FROM pg_index WHERE indexrelid =
-- to_regclass('agent_object_access_denials_repeat_idx')` is false, run `DROP
-- INDEX CONCURRENTLY agent_object_access_denials_repeat_idx` first.
CREATE INDEX CONCURRENTLY IF NOT EXISTS agent_object_access_denials_repeat_idx
    ON agent_object_access_denials (user_id, agent_user_id, object_id, decided_at);
