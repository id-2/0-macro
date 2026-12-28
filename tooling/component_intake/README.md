# Offline component intake

A reviewer can inspect an existing extension manifest at a fixed commit and
estimate the component pool for one agreement and accounting window. Nothing
is installed, published, granted, sent or paid. No extension handlers run.
Use Python 3.10+, Git with `--no-lazy-fetch`, and `just`.

## Review a checkout

Use a trusted local clone made by the operator, with an ordinary `.git`
directory. Do not use repository metadata supplied by a contributor.
Supply an independently reviewed GitHub repository URL, full lowercase
40-character commit ID, both tracked file paths and a license identifier.

```sh
just tooling/component_intake/run /absolute/checkout \
  --repo https://github.com/example/example \
  --commit "$PIN" --manifest rox-extension.json \
  --license-file LICENSE --license MIT
```

The tool checks a single local HTTPS origin and matching HEAD. It inspects
regular Git blobs up to 512 KiB directly, ignoring worktree edits, symlinks,
object replacements and lazy fetching. Repository paths use ASCII letters,
digits, dots, underscores, slashes and hyphens. A local origin can be changed
and cannot prove authorship. The reviewer must verify the upstream commit,
publisher rights, license text and redistribution terms independently.
The declared license must match the supplied identifier. No legal evaluation
is performed.

Each proposed tool has the same `package`, `version`, `operation` identity as
the catalog projection, declared capabilities and input/output summaries.
Schema digests describe declarations. They say nothing about handler behavior.
The proposal remains quarantined until separate review, contract checks and
catalog approval. Never grant access based on a hint or this report.

## Preview one settlement window

Add `--preview /absolute/window.json --approval-sha256 "$APPROVED_DIGEST"`
to the command above. The operator supplies an independent pin from the
approved agreement record. It is the lowercase SHA-256 of the `agreement`
object encoded as compact JSON with sorted keys, ASCII escaping, and no
trailing newline. The pin checks content consistency. Authentication of the
approval, provider receipts and refund references belongs upstream.

For a proposed operation with an output schema, a window might contain

```json
{
  "agreement": {
    "id": "agreement-1",
    "proposalId": "<proposalId from reviewed report>",
    "approvedBy": "reviewer-1",
    "approvalRef": "decision-1",
    "poolBps": 1000,
    "shares": [{"operation": "extract", "recipient": "author-1", "weightBps": 10000}]
  },
  "lines": [
    {"id":"invoice-line-1","agreement":"agreement-1","kind":"settled","against":null,"cents":4900},
    {"id":"refund-line-1","agreement":"agreement-1","kind":"refund","against":"invoice-line-1","cents":390}
  ]
}
```

Use one currency in integer cents after fees and tax adjustments, opaque
recipient references and stable provider **line** IDs. The full window must
include the original settlement behind each refund. Exact duplicates collapse.
Conflicting IDs, unmatched and excess refunds fail. Shares use unique operation
names within the pinned package and sum to 10,000 basis points. The pool is
rounded down once. Spare cents go to the largest remainders in operation-name
tie order. This is a stateless preview. Never add overlapping window totals.

`just tooling/component_intake/check` runs a temporary repository scenario
with the bundled factory manifest, synthetic output declarations and fixture
license text. It exercises pinning, symlinks, license mismatches, settlement
replay, payment reversals and rounding without contacting a remote.
