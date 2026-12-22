-- The foreign key to "User" briefly locks it against writes; don't queue
-- behind a long transaction.
SET LOCAL lock_timeout = '5s';

-- A revoked address: the mailbox and its mail stay, readable by the agent's
-- team admins, but it sends nothing and takes no new mail. Set once; NULL
-- while the address is active. revoked_by is the team admin who revoked it,
-- NULL again once that account is deleted. Nullable columns without
-- defaults: no rewrite, and code from before this migration never reads them.
ALTER TABLE agent_mailboxes
    ADD COLUMN revoked_at TIMESTAMPTZ,
    ADD COLUMN revoked_by TEXT REFERENCES "User"(id) ON DELETE SET NULL;
