# Release QA on the self-hosted controller

Use the approved control checkout and the existing [frontend target](production-rox-one.md#10-build-and-deploy).
Run from the dedicated trusted account that can independently verify the published artifact.
Keep the worker in another unprivileged account with no write access to the controller, its Python
path, target configuration, ledger, publisher or metering input. Do not use a worker-supplied
control path, environment, release target or JSON. This local trust boundary depends on system
permissions. There is no public ingestion API. The policy identifies the worker by configuration.
The controller verifies its own effective UID and checks the worker account exists and is different.
It cannot attest who authored a commit. Before adoption, run a denial test as the actual worker
against the protected directory and the controller checkout.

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

Use a UTC Unix timestamp in seconds. Allow 1–100 unique cases, normally five. Only credential-free,
public HTTPS routes with static paths on the standard port are supported. A direct route must
return 200. A different target requires exactly one 308 to that destination followed by 200.
Each final body must be nonempty, at most 4 MiB and match the pinned SHA-256. The controller
pins DNS to a public address and sends no cookies. Use service egress controls as well.
Budget 10 seconds per case within the existing 300-second verification deadline.
Keep suites short because verification owns the publication lock. Dynamic content, login,
mail delivery and end-user interactions need different evidence.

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
Archive the protected order, the matching static verification receipt and the QA report
together before any subsequent verification overwrites the static receipt. SHA-256 identifies
content. The private controller and access controls establish who can attest to it.

| Command | Exit semantics |
|---|---|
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

For a metered session replace `model-free` in the original job with the unique root
session ID, and replace null in the cost envelope with the raw WorkCostReport returned
by `rox.work-cost` / `cost-status` using that session and `includeChildren: true`.
Check completeness at the source. A self-consistent subset cannot prove absence of
omitted calls. Direct amounts exclude calls and each other. Record unknown costs as null.

```bash
python3 -m rox_automation.release_qa --control /srv/qa/demo price first
python3 -m rox_automation.release_qa --control /srv/qa/demo resolve "$incident" "$occurrences"
```

- Price once per receipt. A partial record can be completed with an updated envelope
  retaining metered IDs and at least the known subtotal. An identical retry is a no-op.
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
