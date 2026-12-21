-- no-transaction
-- Step 1 of 2 down: safe at any time before step 2, while the primary key on
-- (operation_id) remains intact.
DROP INDEX CONCURRENTLY IF EXISTS password_write_intents_team_operation_item_key;
