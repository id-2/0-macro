SET LOCAL lock_timeout = '3s';

-- Export previews already pin the reviewed event IDs. Domain previews instead
-- pin the target and the exact before/after projection returned to the owner.
ALTER TABLE owner_command_previews ADD COLUMN impact_sha256 BYTEA
    CHECK (octet_length(impact_sha256) = 32);

-- Never replay a directory snapshot or an access decision. Domain receipts
-- carry only durable object identifiers and counters from the original change.
CREATE TABLE owner_change_receipts (
    command_id UUID PRIMARY KEY REFERENCES owner_commands(command_id),
    result JSONB NOT NULL
);
CREATE TRIGGER owner_change_receipts_append_only
    BEFORE UPDATE OR DELETE OR TRUNCATE ON owner_change_receipts
    FOR EACH STATEMENT EXECUTE FUNCTION reject_owner_history_changes();
