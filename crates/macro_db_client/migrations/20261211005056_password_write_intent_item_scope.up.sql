-- no-transaction
-- Step 1 of 2 for item-scoped write intents (F3): add the composite unique key
-- (team_id, operation_id, item_id) while keeping the existing primary key on
-- (operation_id) so currently deployed pods running ON CONFLICT(operation_id)
-- continue to work during rollout. Step 2 drops the (operation_id)-only key
-- in a later deploy once all writers use ON CONFLICT DO NOTHING.
-- Existing rows are unique by operation_id alone, so this build meets no
-- duplicate. Must stay a single statement (CONCURRENTLY cannot run inside a
-- transaction). IF NOT EXISTS does not repair an INVALID index from an
-- interrupted build; drop it concurrently before retrying.
CREATE UNIQUE INDEX CONCURRENTLY IF NOT EXISTS password_write_intents_team_operation_item_key
ON password_write_intents (team_id, operation_id, item_id);
