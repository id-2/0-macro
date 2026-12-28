# Component Genome

Explore bundled tools, see which data can flow between them, and prioritize
missing components on a local checkout. Python 3.10+ and just are sufficient
for the standalone commands. Use absolute input paths. Reports may contain
private inputs. Keep them outside the repository.

```sh
just tooling/genome/check
just tooling/genome/run inventory
just tooling/genome/run trial
just tooling/genome/run plans --grant tasks.read
just tooling/genome/run template --fields quote promise deadline draft --lead 60
```

The inventory considers the most recently published timestamp per package
and skips a latest release outside the published bundled set. The identifier
is a tuple of package, version and operation. The release hash is copied
from the index. This tool does not verify catalog signatures. It assumes a
trusted local checkout and never imports an external proposal as a release.

## Boundaries

For four packages, sources.json pins the exact manifest and Rust handler bytes
reviewed for the output projections. These 12 schemas describe successful
results before transport wrapping. They are maintained by hand, separate from
signed manifests. Review code and contracts together before updating a pin.
A byte change stops the projection. Changes in dependencies or runtime
behavior still require integration tests. Operations with unknown outputs
stay visible in inventory but cannot contribute links.

The planner joins reviewed ports by semantic identity. A graph ID and a
task ID cannot match just because both are strings. Each suggestion lists
missing declared permissions, remaining required inputs, list selection
criteria and checks on target values. A write hint with only read scopes
gets an explicit warning. For example, graph execution requires confirmation
even when the sessions read scope has been provided. Never use an empty
missing-grants list as authorization. There is no executor in this CLI.

Use `just tooling/genome/run bind "$PWD/example.json" --grant tasks.read --grant tasks.write`
with this local example to preview a single proposed input.

```json
{
  "from":["rox.factory","0.1.0","board"],
  "to":["rox.factory","0.1.0","assign"],
  "result":{"tasks":[{"id":"build1","title":"Example","role":"planner","blocked":false,"blockedReason":null}],"verdicts":[]},
  "select":"build1","inputs":{"role":"builder"}
}
```

The result must match the pinned output projection. Use a unique row ID
for collections and null for a direct field. Selecting an invalid graph or
overwriting a bound field fails. The validation subset covers the pinned
examples only. No live state or receipt provenance is verified.

## Rank primitive gaps

`just tooling/genome/run gaps "$PWD/demand.json"` accepts an array of records
like the following. Use opaque IDs, one stable dependency set per app.

```json
[
  {"org":"org1","app":"inbox","needs":[["example","1","extract"]]},
  {"org":"org2","app":"digest","needs":[["example","1","extract"],["example","1","format"]]}
]
```

Extract is the only catalog gap for inbox. Digest also needs format and
does not count as unlocked by either alone. Distinct apps with one blocker
rank first, followed by distinct organizations for those apps, then overall
coverage. Duplicate observations add no demand. This counts declarations,
not purchases or runnable products. Verify wiring and demand separately.
A missing output contract, version mismatch and absent operation generate
different review drafts. Unknown schemas and implementations stay null.

With the Factory tooling also installed, run `just tooling/genome/check-factory`
with Bash and jq. This exercise passes a gap's stable study ID to synthetic
bids, checks preview against a disposable journal and compares the resulting
assignment with the proposed input. Operator-reviewed budgets and offers
remain separate inputs. The template command emits the version 1 layout
accepted by the client commitments editor. It accepts only field order and
reminder lead time, with no message content.

## Compare lookup strategies

The trial compares an exhaustive linear scan with qualified lookups on
the same loaded records. It also measures collisions with intentionally
incorrect short keys and probes missing versions. The check injects a bad
candidate to exercise fallback to the reference within one replay. Timings
are warm full batches, excluding construction, validation, transport and
tool execution. No result switches a production implementation.

## Trace a contract to its Rust implementation

The optional graph command needs Bun, the SDK MCP dependencies and a local
repository definition snapshot. Use a trusted private store outside the
checkout. It holds source code. The following example also uses jq and the
definition index CLI.

```bash
store=$(mktemp -d)
index=tooling/definition_index/justfile
just -f "$index" index snapshot "$store" --path crates/extensions/extension_packages/src/ > "$store/raw.json"
base=$(jq -r .id "$store/raw.json")
just tooling/genome/graph "$store" "$base" > "$store/links.json"
rev=$(jq -r .id "$store/links.json")
root='extension:rox.factory@0.1.0/board'
handler=$(jq -r --arg root "$root" '.links[] | select(.label == $root) | .handler' "$store/links.json")
just -f "$index" index slice "$store" "$rev" "$root"
just -f "$index" index trace "$store" "$rev" "$handler"
just tooling/genome/check-graph
```

Each linked operation is a JSON contract node with a declared edge to one
Rust method. A slice includes the input and output schemas, required scopes
and handler source. Reverse traces can identify which operations depend on
a method. This is a static mapping, with partial dependency coverage. It
does not prove runtime dispatch or authorize any operation.

The graph command writes a new revision with the raw snapshot as its parent.
The original remains intact. Repeating it on the same raw snapshot and
catalog returns the same ID. For each new code snapshot, attach contracts
to the raw revision again. Existing labels, missing methods, stale source
or a changed local projection fail the join. Other tools stay unlinked.

Review pins in `sources.json` together. Each package pins the handler file
and manifest bytes, the output schema map as compact key-sorted ASCII JSON,
and the receiver and source hash of each method. The latter is the
`sourceHash` reported by `index show`, independent of inferred dependencies.
Comparing method text cannot establish the freshness of other files in the
snapshot. Rebuild it after a checkout change.
