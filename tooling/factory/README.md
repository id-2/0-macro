# Factory workload ledger

A local operator can compare bids, allocate a period budget, reconcile work and
check which experiments have earned another round. This is an offline tool for
a trusted operator on a POSIX host with Python 3.10+ and `just`. It never
dispatches work, charges a wallet, publishes an extension or contacts a service.
The journal contains opaque references only. Keep it outside the checkout.

## Try a full period

Run these commands at the repository root. Pass absolute paths because the
recipes run in this directory.

```sh
period="$(mktemp -d)"
just tooling/factory/scenario 1000 > "$period/input.json"
just tooling/factory/run preview "$period" "$period/input.json"
just tooling/factory/run apply "$period" "$period/input.json"
just tooling/factory/run report "$period" --at 5
just tooling/factory/run report "$period"
just tooling/factory/run report "$period" --html > "$period/overview.html"
just tooling/factory/check
```

The generated batch is synthetic. It includes 1,000 profiles and 30 studies.
Six obtain a pilot, two qualify for expansion. The 39 assignments include
one subtask and one rejected deliverable. Final spend is 2,320 of 4,200
cents with 6 of 45 review minutes left. The five-event replay shows 40 cents
spent and 110 still reserved. The original 150-cent hold covers both the
parent and its delegate.

## Operator workflow

One folder represents one accounting period and one organization. Supply a
JSON array of events per batch, or `-` for stdin. Run `scenario 4` for the
smallest roster example. The first two events can also be supplied alone.

```json
[
  {"id":"open","actor":"owner","action":"open","data":{
    "budget":1500,"minutes":45,"review_minutes":1,"minimum":2,
    "caps":{"explore":100,"pilot":200,"scale":400},
    "agents":[{"id":"a1","role":"builder","scopes":["project"],"accepted":9,"attempts":10}]
  }},
  {"id":"award","actor":"owner","action":"award","data":{
    "task":"build1","parent":null,"study":"commitments","role":"builder",
    "scope":"project","limit":100,"deadline_seconds":45,"failure_cost":400,
    "offers":[{"agent":"a1","quote":70,"seconds":35}]
  }}
]
```

- `queue PERIOD ORDERS` ranks root awards by eligible stage (expansion first),
  realized net receipts, repeat use and event ID. It greedily allocates the
  remaining capacity on a copy, prints the chosen array to stdout and reports
  skipped bids on stderr. Empty output array means no new orders. It does
  not solve for a global optimum.
- `preview PERIOD BATCH [--at N]` replays the first N stored events (all by
  default), then evaluates the proposed batch in memory. Fork at zero to try
  a different policy with a fresh opening event. A preview makes no reservation.
- `apply PERIOD BATCH` recomputes winners against current capacity, so check
  the applied report before handing off tasks. A directory lock serializes
  local writers. Each valid batch atomically replaces `factory-v1.json` after
  flushing it. Invalid batches add no events. Exact redeliveries are ignored.
  Reusing an event ID with a different payload is an error.
- `report PERIOD [--at N]` reconstructs assignments and funnel metrics.
  Add `--html` to print a standalone Russian dashboard of budget, review
  capacity, workload, evidence and stage priorities at that event. Open it
  locally or print to PDF. It has no scripts, remote assets, task or group
  identifiers. Keep aggregate financial data private. The priority counts
  show readiness before checking offers. They do not reserve capacity.
  The `assign` projection matches the existing factory role tool's input.
  The roster uses roles from its [manifest](../../extensions/rox.factory/rox-extension.json).
  Replay with a compatible manifest and version of this tool.

## Evidence and limits

Actor names identify **trusted input channels**. The operator is responsible
for authenticating each source and verifying artifact and receipt references
before import. Never expose the CLI or period directory directly to agents.
IDs must contain 1–96 ASCII letters, digits, underscores or hyphens. Prices,
caps and costs are integers in cents. An unknown price cannot be submitted
as a zero quote.

| Action | Actor and fields | Rule |
| --- | --- | --- |
| `open` | Owner, once per period | Fix attention, budget, study caps, minimum groups and roster history. |
| `pause` | Owner, `paused` boolean | Block new grants and delegates. Outstanding work can still settle. |
| `award` | Owner or assigned parent worker, fields above | One open root per study and one task per worker. A child stays in scope and fits within its parent's uncommitted hold. |
| `submit` | Assigned worker, `task`, `artifact` | Pin one artifact once all delegates are settled. |
| `settle` | Reviewer, `task`, `artifact`, unique `proof`, boolean `accepted`, `cost` | Match the exact submitted artifact. To close an abandoned assignment reject with null artifact before submission. Reconcile actual spending first. |
| `measure` | Meter, `study`, `group`, `kind`, `amount` | One ordered sequence per organization and study. Record `used`, `repeated` with zero amount, then `paid` and optionally `refunded` for the identical positive amount. |

Each bid needs the requested role, project scope, availability and a duration
within the quoted deadline. Rank by quote plus failure cost times estimated
failure probability, using one prior success and one prior failure. Speed
then agent ID break ties. Actual timeouts require an operator reconciliation.
The failure estimate ranks offers only. Reserve a task limit and a fixed
review slot at award. Review time stays consumed even on rejection.
Settlement includes the worker's own cost up to its quote, never child costs.

An accepted exploration can collect usage. Independent repeat usage by
`minimum` distinct groups unlocks a pilot. After an accepted pilot, expansion
requires that many paying groups after refunds and positive net receipts
covering the expansion limit. Refunds reduce the reported balance without
rewriting earlier decisions. Failed work counts against the same stage cap.
These are bounded pilot rules, not a subscription or payment ledger.
