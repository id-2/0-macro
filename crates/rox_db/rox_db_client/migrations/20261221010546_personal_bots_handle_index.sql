-- no-transaction
-- An owner's live personal bots have distinct handles, ignoring case. Bots
-- without an agent and agents on other runtimes may repeat a handle.
--
-- If the build is interrupted, or fails on a duplicate handle saved after the
-- previous migration, it leaves an INVALID index behind. To recover:
-- DROP INDEX CONCURRENTLY bots_personal_handle_idx, run the statement of
-- 20261221010543_personal_bots_distinct_handles.sql again, then migrate again.
CREATE UNIQUE INDEX CONCURRENTLY bots_personal_handle_idx
    ON bots (owner_user_id, lower(handle))
    WHERE personal AND deleted_at IS NULL;
