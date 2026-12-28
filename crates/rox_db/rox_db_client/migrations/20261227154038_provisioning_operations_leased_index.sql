-- no-transaction
-- Finds the operations whose worker stopped before recording a result
-- (`release_lost_operations`), which every provisioning tick looks for. Only
-- operations being worked on carry a lease, so this index holds a few entries.
-- The predicate must match the query's.
-- Single statement: CONCURRENTLY forbids the implicit transaction of a
-- batch. No IF NOT EXISTS, so an INVALID index left by an interrupted build
-- fails the next run instead of passing: drop it by hand and run again.
-- Check with:
--   SELECT indexrelid::regclass FROM pg_index WHERE NOT indisvalid;
CREATE INDEX CONCURRENTLY idx_provisioning_operations_leased
    ON provisioning_operations (lease_until)
    WHERE state = 'processing';
