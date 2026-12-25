-- Whether the session's conversation is pinned to its selected model, so no
-- title, activity line or tool hands it to another one. Copied from the
-- runtime's session setting by the log writer before the setting is confirmed.
-- Replicas on older code never set it, which reads as unpinned; a session
-- pinned before this column is copied when its log is next written.
-- A constant default on a NOT NULL column is metadata-only.
SET LOCAL lock_timeout = '5s';
ALTER TABLE agent_session
    ADD COLUMN processing_pinned BOOLEAN NOT NULL DEFAULT false;
