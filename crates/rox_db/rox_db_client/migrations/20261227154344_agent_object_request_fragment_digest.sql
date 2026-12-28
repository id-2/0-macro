-- SHA-256 of the document text a fragment request selected when the agent
-- asked, so an edit cannot put other text under an approved range.
SET LOCAL lock_timeout = '5s';

ALTER TABLE agent_object_access_requests
    ADD COLUMN fragment_digest BYTEA;
