# storage_recount

Counts uploads stored before `document_storage_usage`, or while servers
without it ran. Run it only as
[the runbook](../../docs/runbooks/storage-usage-recount.md) says.

- `recount.py` reads the bucket listing, asks, writes the journal and calls
  psql. `recount.sql` decides what is due and writes one account per
  transaction. Neither prints a key: keys hold email addresses.
- The write takes locks in the upload finalizer's order: usage rows first, the
  account last. Keep it so.
- Do not write `used_bytes`: the triggers of migration `20261227233000` do.

## Checks

`python3 -m unittest discover tooling/storage_recount`. The database tests run
with `RECOUNT_TEST_PSQL="psql -h 127.0.0.1 -U postgres -d <migrated database>"`
on a scratch server; each test copies the database and drops the copy.
