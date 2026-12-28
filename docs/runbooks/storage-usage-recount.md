# Recount storage used by earlier uploads

`storage_accounts.used_bytes` grows with each upload recorded in
`document_storage_usage`. Uploads stored before that table existed have no row,
so accounts from that time carry `usage_complete = FALSE`: their number is a
lower bound, and the app says "at least". An account created later is exact if
none of its documents was missed when its row was made.

`tooling/storage_recount/recount.py` finds every stored version without a row,
whenever it was uploaded, so it also repairs uploads made while older servers
ran after a rollback. It needs Python 3.11, psql and the AWS CLI. Without
`--execute` it writes nothing.

Writing changes many accounts. It is a release step of its own, after the
release is accepted, and needs the owner's approval.

## What counts

- Only documents owned by a person. Team and bot documents, email attachments
  and static files have no account to count against.
- Every kept version, one object `{owner}/{document}/{version}` each.
- Word files: the upload expires after a day, so the tool adds up the different
  stored parts, or takes `original.docx` when there are none. This can differ
  from the size a new upload is counted with. `word_estimates` says how many.
- Documents in the trash, until they are deleted for good.
- Not documents with a `storage_object_providers` row: they are counted already.

## Steps

1. After a rollback and return, run `storage-usage-return.sql` from the release
   runbook before the new servers start. It marks such accounts as "at least".
   The recount finds their versions with or without that mark.
2. Check that the new servers run, and take a database backup.
3. List the bucket named by `DOCUMENT_STORAGE_BUCKET`. This only reads. The
   file holds email addresses: keep it on the server and delete it afterwards.

   ```bash
   umask 077
   aws s3api list-objects-v2 --bucket "$DOCUMENT_STORAGE_BUCKET" \
     --query 'Contents[].[Key,Size]' --output text > listing.tsv
   ```

   Add `--endpoint-url` for storage that is not AWS.
4. Compare. `--psql` is any command that opens psql, `docker exec -i` included.

   ```bash
   python3 tooling/storage_recount/recount.py --psql "psql $DATABASE_URL" --listing listing.tsv
   ```

   One line per account that is due, then the total:

   ```text
   account	counted_now	to_add	after	no_object	state
   0a000000-0000-0000-0000-000000000001	0	134	134	1	due
   mode=dry_run due=1 differs=0 complete=0 add_bytes=134 add_versions=4 word_estimates=2 no_object=1 objects=7 other_objects=2
   ```

   - `differs`: the total is not the sum of the account's rows. The tool leaves
     such accounts alone; find out why first.
   - `no_object`: versions with nothing in the bucket, such as an upload that
     was never finished. They add nothing. Many of them mean the wrong bucket
     or an incomplete listing: stop.
5. Write. Repeat the reported `no_object` number to confirm it was looked at.

   ```bash
   python3 tooling/storage_recount/recount.py --psql "psql $DATABASE_URL" --listing listing.tsv \
     --execute --database <name> --allow-no-object <N> --journal recount-journal.json
   ```

   It asks for `yes`, then prints
   `accounts_recounted=1 accounts_left=0 versions_added=4 bytes_added=134 journal=...`.
   Exit codes: 0 done, 1 some accounts were left as they were, 3 refused before
   writing.
6. Compare again with a new listing: `due=0`. Delete the listings.

Uploads and deletions can go on meanwhile: a size the servers record wins. Each
account is one transaction, so an interrupted run leaves whole accounts, and
running it again, with a new journal, finishes the rest.

## Undo

```bash
python3 tooling/storage_recount/recount.py --psql "psql $DATABASE_URL" \
  --undo recount-journal.json --database <name>
```

This deletes only the rows that run added, which lowers the totals again, and
marks its accounts "at least".
