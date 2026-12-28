# Release QA on the self-hosted controller

Use the approved control checkout and the existing [frontend target](production-rox-one.md#10-build-and-deploy).
Run from the dedicated trusted account that can independently verify the published artifact.
Keep the worker in another unprivileged account with no write access to the controller, its Python
path, target configuration, ledger, publisher or metering input. Do not use a worker-supplied
control path, environment, release target or JSON. This local trust boundary depends on system
permissions. There is no public ingestion API. The policy identifies the worker by configuration.
The controller verifies its own effective UID and checks the worker account exists and is different.
It cannot attest who authored a commit. Before adoption, run a denial test as the actual worker
against the protected directory, meter and controller checkout. Use the publisher identity
that owns the publisher state, can inspect the container and can inspect Git as the checkout
owner. A container test with synthetic accounts does not qualify the deployment accounts.

## Setup

Choose a separate absolute physical directory per tenant outside anything served, built or
published. Protect its parents against replacement. Use mode 0700 for the directory and 0600
for inputs owned by the evaluator. Install files by atomic rename before starting a command.
Use opaque IDs only. The following reserved example addresses and identities are illustrative.

- `release.json` is the same target JSON used by `rox_automation.release --config`.
- `policy.json` pins the tenant, distinct numerical system users and intake limits.
- `job-first.json` is the operator-approved order. Pin the actual build and obtain the
  expected content digest from the approved artifact independently of the live response.

```json
{"tenant":"demo","evaluator_uid":2101,"worker_uid":2102,"max_open":3,"max_running":1}
```

```json
{
  "tenant":"demo", "owner":"quality", "order":"release-7", "attempt":"first",
  "revision":1, "release_id":"build-7", "sha":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "session_id":"model-free", "deadline":2000000000,
  "scenarios":[{
    "id":"notes", "url":"https://docs.example.com/old",
    "target":"https://app.example.com/notes",
    "sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
  }]
}
```

Select the session **before the first run**. For a metered attempt set `session_id` to its
unique root session ID. Use `model-free` only when no model calls are made. The job becomes
immutable on first submission, including a deferred submission. Never edit the job afterward.

Use a UTC Unix timestamp in seconds. Allow 1–100 unique cases, normally five. Only credential-free,
public HTTPS routes with static paths on the standard port are supported. A direct route must
return 200. A different target requires exactly one 308 to that destination followed by 200.
Each final body must be nonempty, at most 4 MiB and match the pinned SHA-256. The controller
pins DNS to a public address and sends no cookies. Use service egress controls as well.
Budget 10 seconds per case within the existing 300-second verification deadline.
Keep suites short because verification owns the publication lock. Dynamic content, login,
mail delivery and end-user interactions need different evidence.

## Initialize once

Install the policy and target first. Only a fresh tenant directory may be initialized.

```bash
export PYTHONPATH="$PWD/tooling/rox-automation"
python3 -m rox_automation.release_qa --control /srv/qa/demo init
```

Every other command requires an existing ledger matching the tenant and both user IDs.
A missing file, incomplete schema or identity mismatch stops the command. Never run init
to recover a lost ledger. This schema supersedes the unreleased prototype. Preserve old
test ledgers separately, without importing their verdicts.

## Run after publication

```bash
export PYTHONPATH="$PWD/tooling/rox-automation"
python3 -m rox_automation.release_qa --control /srv/qa/demo run first
python3 -m rox_automation.release_qa --control /srv/qa/demo report first
python3 -m rox_automation.release_qa --control /srv/qa/demo status
```

The CLI calls the existing verifier for the approved release and SHA. It independently
collects observations while the same release lock is held. A successful static receipt
alone does not imply route acceptance. A confirmed defect is a useful, accepted QA report
with a failed release. Missing proof, timeout or an expired lease blocks acceptance.
The private ledger retains the original static proof with the attempt even when a new verification
overwrites the publisher's latest file. Use `proof first` only in a private terminal. It includes
the origin and asset names. Ordinary reports expose a digest and counts. The proof and probes use
one trace ID and a different span for every GET. Locate it in the ingress logs via `traceparent`.
The client identifies itself as `Rox-Release-QA/1.0`. An edge denial is insufficient evidence
of an outage. Keep access controls in place. SHA-256 identifies content. Only the private
controller and access controls establish who can attest to it.

| Command | Exit semantics |
|---|---|
| init | 0 after creating a new private ledger, 2 if the file already exists |
| proof | 0 for the verified original static receipt, 2 if missing or inconsistent |
| audit | 0 after inspecting a consistent snapshot. Always compare counts and the last event with the independent checkpoint |
| run | 0 only for a fresh PASS, 1 for FAIL or BLOCKED, 3 for duplicate, expired, held or superseded attempts |
| report, status | 0 when read successfully. Reading never authorizes release |
| price | 0 when the order can enter cost analysis, 4 for missing costs or acceptance |
| resolve | 0 for closure or an identical retry at that version |
| All | 2 for invalid configuration, conflicting evidence or storage error |

Keep this check advisory until calibrated. It does not emit a daemon publication receipt,
modify release queue state, approve a PR or trigger the next task. Inspect both the exit
code and the latest attempt. Never use an old PASS to advance deployment.

## Costs and recovery

After the run, the trusted meter supplies `cost-first.json`. Copy the exact digest from
the corresponding element of `attempts`. Example values are illustrative USD millionths.

```json
{
  "receipt_digest":"cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
  "cost":{"work_cost":null,"compute_micros":100,"browser_micros":20,"other_micros":0,
          "human_minutes":2,"micros_per_minute":500000}
}
```

For a metered session set `work_cost` in the cost envelope to the raw WorkCostReport returned
by `rox.work-cost` / `cost-status` using that session and `includeChildren: true`.
Check completeness at the source. A self-consistent subset cannot prove absence of
omitted calls. Direct amounts exclude calls and each other. Record unknown costs as null.
When the known amount exceeds the exact JSON integer range (2^53 − 1), `known_micros`
is a decimal string. The reason is `cost_overflow`, the total remains unset and economic
acceptance stays blocked. This applies to individual attempts and the combined order.

```bash
python3 -m rox_automation.release_qa --control /srv/qa/demo price first
python3 -m rox_automation.release_qa --control /srv/qa/demo resolve "$incident" "$occurrences"
```

- Price once per receipt. A partial record can be completed with an updated envelope
  retaining metered IDs and at least the known subtotal. Cache costs cannot exceed the
  call total except for one micro of independent rounding on their sum. An identical retry is a no-op.
  Repeated usage across attempts conflicts. A final cost is sealed. An order includes
  both attempts and stays unpriced if either lacks a complete cost.
- Use a new attempt ID, revision 2, same owner, order, verifier, target configuration
  and exact scenarios for one retest. A corrected build may have a different SHA and
  release directory. Changes to criteria require a separately authorized order.
- A full queue holds new work. Retests still need a free execution slot. Inspect
  incident age, reason and latest attempt. Acknowledge only after checking the
  cause. Resolve with the current key and occurrence count. A later failure reopens
  the incident. Run each deferred ID again after capacity returns. There is no scheduler.
- A new ledger operation expires late deferred jobs and abandoned runs. The maximum
  lease is 30 minutes. Inspect the report before retrying. Never edit the SQLite file
  to clear holds. Snapshot with SQLite backup, protect and restore the control files
  together. Keep proofs only for the agreed retention period.
- To disable, stop invoking this optional command and keep the ledger for audit.
  No production schema change is needed. Use the existing release rollback procedure
  for the application itself. The controller never moves money.


## Rehearse recovery before a live order

1. Pause intake and quiesce all writers, including the trusted meter. Record `audit` output
   and the last accepted order and trace in a separate protected location.
2. Back up the database using the SQLite backup API. Copy the matching policy, release,
   job and latest submitted cost files. Preserve private permissions and verify that a
   second audit on the source agrees. Do not copy a running database as an ordinary file.
3. Restore into a separate private directory, with the same UID mapping and no access
   to publication. Use the original target configuration. Do not run init or run.
4. Check the restored copy before any operation that might expire a reservation.

```bash
python3 -m rox_automation.release_qa --control /srv/qa/restored audit
python3 -m rox_automation.release_qa --control /srv/qa/restored proof first
```

Audit is read-only. It checks SQLite integrity and foreign keys, matches the original jobs
and criteria, validates receipt and static evidence digests, and recalculates recorded costs
and usage IDs from the matching envelopes. It reports attempts, pending work, proofs, metered
attempts (including partial ones) and the latest event sequence. It cannot detect a consistent
but stale snapshot without the independent checkpoint, prove completeness of external meters,
or authorize a release. Stop if a file or checkpoint differs. Reconcile pending attempts and
the source of charges before restoring service. On a normal ledger operation, expired leases
become blocked exactly once. A historical success does not permit a second run.
