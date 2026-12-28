-- An edit an agent suggests for the text a document discussion is on. Each is the
-- payload of one reply, and changes the document only once a person accepts it.
-- The foreign key briefly locks comms_message_threads against writes; keep this
-- file short.
SET LOCAL lock_timeout = '3s';

CREATE TABLE document_suggested_edits (
    -- The reply that carries the suggestion. Written before that reply is posted,
    -- so no reader sees the reply without it; hence no foreign key.
    message_id UUID PRIMARY KEY,
    -- The discussion, not the document: a discussion moves with its text.
    thread_id UUID NOT NULL
        REFERENCES comms_message_threads (root_id) ON DELETE CASCADE,
    original_text TEXT NOT NULL,
    replacement_text TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending'
        CONSTRAINT document_suggested_edits_status
        CHECK (status IN ('pending', 'applying', 'accepted', 'rejected')),
    -- When the running accept started; an old one was interrupted.
    claimed_at TIMESTAMPTZ,
    decided_by TEXT,
    decided_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- A discussion's suggestions, and the cascade from comms_message_threads.
CREATE INDEX document_suggested_edits_thread
ON document_suggested_edits (thread_id, message_id);
