-- Down migration for Rox extensions v0.2 core additions.
SET LOCAL lock_timeout = '5s';

DROP INDEX IF EXISTS extension_secret_bindings_profile_idx;
DROP TABLE IF EXISTS extension_secret_bindings;

DROP INDEX IF EXISTS extension_curator_draft_queue_dedup_idx;
DROP INDEX IF EXISTS extension_curator_draft_queue_state_idx;
DROP TABLE IF EXISTS extension_curator_draft_queue;

DROP INDEX IF EXISTS agent_session_source_acting_session_id_idx;
