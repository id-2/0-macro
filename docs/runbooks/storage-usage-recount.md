# Recount storage used by earlier uploads

`storage_accounts.used_bytes` grows with each upload recorded in
`document_storage_usage`. Uploads stored before that table existed have no row,
so accounts from that time carry `usage_complete = FALSE`: their number is a
lower bound, and the app says "at least". An account created later is exact if
none of its documents was missed when its row was made.

The recount writes to every existing account. It is a release step of its own
that needs the owner's approval, and there is no tool for it yet.

## What to count

- Only documents owned by a person (`"Document".owner` joined to
  `account_user_links.user_profile_id`). Team and bot documents, email
  attachments and static files have no storage account to count against.
- Every kept version: one `DocumentInstance` row is one object under
  `{owner}/{document}/{version}` in the document bucket. Word files are kept as
  parts; their size is the upload's, or the sum of the parts when the upload is
  gone.
- Documents in the trash count until they are deleted for good.
- Documents with a `storage_object_providers` row are counted already.

## Steps

1. Take a database backup and note the time the new services went live. An
   account created between the migration and that time may have uploads nobody
   counted: set `usage_complete = FALSE` for those too.
2. List the bucket's objects with their sizes, read only.
3. Write the matching rows to a scratch table and compare: rows without an
   object, objects without a row, and the total per account. Resolve the
   differences before going on.
4. Insert into `document_storage_usage` in batches of one account, with
   `ON CONFLICT DO NOTHING`, so uploads recorded since the release keep their
   size. The triggers update `used_bytes`; do not write it.
5. In the same transaction set `usage_complete = TRUE` for that account.
6. Compare `used_bytes` with the sum of the account's rows in
   `document_storage_usage` and `storage_object_providers`.

To undo one account, delete the rows the recount inserted (their `created_at`
is the recount's) and set `usage_complete` back to `FALSE`.
