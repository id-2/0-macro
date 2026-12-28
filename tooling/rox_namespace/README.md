# First-party names

`protected.json` is the shared routing and admission list. It contains public
service labels, site paths, mail roles and protected brand spellings, including
short names that today's handle grammar does not permit. The site router consumes
the entire list for short aliases. Rust, TypeScript and the operator backfill
use the syntactically eligible subset. Adding an entry grants no DNS, delivery,
login, membership, profile publication or billing rights.

From the repository root, edit the sorted array and run
`python3 checks/checks/python/rox_namespace.py --write`. CI runs the same
command without `--write` to reject stale copies. Existing profiles, invites,
mail delivery and SSO reconciliation read through `MailboxHandle::parse` or
`parse_normalized`. Those methods retain the pre-rollout exclusions. Admission
must use `parse_claim`, including imports and administrative tools. The shared
claim transactions enforce ownership even for pre-parsed handles.

The immutable identity is the account or team ID. Generate profile links as
`https://rox.one/@handle`. Before deploying an alias or assigning a mail role,
check the preflight for prior ownership. Never let a short site path or email
forwarding rule override a live or historical user binding. Keep verified
profiles reachable at their explicit URL. Recheck both the profile server and
the statistics proxy before routing traffic.

## Operator data migration

No schema changes or historical migration edits. Run from the root, using the
already configured libpq service for the intended database. Verify that service
and database separately. Keep output outside version control. Use a private
directory on durable storage that supports file and directory fsync. Export
`PGSERVICE` for both clients and set `RECEIPT_ROOT` to that private directory.
The apply step requires Psycopg 3 (tested with `psycopg[binary]>=3.2,<4`).
The plan and guarded undo still use only Python's standard library and psql.

```bash
set -euo pipefail
umask 077
: "${PGSERVICE:?export the verified libpq service}"
: "${RECEIPT_ROOT:?choose a durable private directory}"
logdir="$(mktemp -d "$RECEIPT_ROOT/namespace.XXXXXXXX")"
receipt="$RECEIPT_ROOT/${logdir##*/}.json"
python3 -B tooling/rox_namespace/migrate.py |
  psql -X -qAt --set ON_ERROR_STOP=on > "$logdir/before.txt"
```

The default transaction only reads. It reports protected names and reasons,
without user IDs or email addresses. Reconcile conflicts before enabling
their corresponding routes. Pending reservations stay untouched. Ask holders
to choose another name if necessary. Re-run after expiration. Deploy the
admission rules to all writers before the data backfill and drain old writers.

```bash
python3 -B tooling/rox_namespace/migrate.py --apply "$receipt"
python3 -B tooling/rox_namespace/migrate.py |
  psql -X -qAt --set ON_ERROR_STOP=on > "$logdir/after.txt"
```

The apply command creates a new private file and syncs it and its directory
before requesting commit. An existing file or failed sync aborts the write.
If interrupted, preserve the original directory even if the client reported
failure. A receipt can exist before commit. Recheck database state with the
plan and compare the receipt revisions before deciding whether to undo. Never
rely on a retry to reconstruct prior state. Keep each run's receipt separately.

The private receipt may contain expired reservation identifiers. Never log or
publish it. The operation
rechecks state under non-waiting, write-excluding locks on the three ownership
tables. Readers continue. Run at low write traffic. A busy table, missing
mailbox directory, insufficient privileges or a two-second statement timeout
aborts the transaction. Migrate only unowned names and expired, unowned
reservations. Accounts, teams, retired names, existing system rows, blocked
mailboxes and legacy usernames are excluded. An empty JSON array means this
run changed no rows. Verify the preflight again after the rollout.

To undo a specific successful backfill use its original release and private
receipt. Keep the API admission rules active until the intended namespace
policy has been verified.

```bash
python3 -B tooling/rox_namespace/migrate.py --rollback "$receipt" |
  psql -X -qAt --set ON_ERROR_STOP=on > "$logdir/undo.txt"
```

Undo removes only unchanged, unowned rows inserted by that run or restores
the expired state of previously expired rows. Revision, timestamps, version,
owner kind and role must still match. Check skipped names individually.
The operation neither reopens retired identities nor renews expired claims.
