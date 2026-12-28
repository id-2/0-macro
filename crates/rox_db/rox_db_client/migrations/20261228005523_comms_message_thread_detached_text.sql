-- The text a document discussion was on, kept when that text is deleted, so the
-- discussion can still say what it was about. NULL when it was never detached.
SET LOCAL lock_timeout = '3s';

ALTER TABLE comms_message_threads ADD COLUMN detached_text TEXT;
