-- no-transaction
-- Keep this a single statement: SQLx batches would create an implicit transaction.
-- `in_progress_email_link.rox_user_id` is an ON UPDATE CASCADE foreign key to
-- `rox_user(id)`. Without this index (matching `in_progress_user_link_rox_user_id_idx`),
-- re-keying an unconfirmed `rox_user` seq-scans `in_progress_email_link` while
-- holding the row lock on `rox_user`. No IF NOT EXISTS on purpose so an
-- interrupted concurrent build fails loudly instead of silently leaving an INVALID index.
CREATE INDEX CONCURRENTLY idx_in_progress_email_link_rox_user_id
    ON in_progress_email_link (rox_user_id);
