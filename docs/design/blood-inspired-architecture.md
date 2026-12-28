# Blood-inspired architecture: baseline and roadmap

Status: BL-01 static architecture review, 2026-12-28. Reviewed main at
`755672c10c2d601642a80f2945961fd333a2c1f8`. This is a proposal, not a
description of new shipped behavior. RV is paused; existing PRs remain
independent. No runtime, deployment or CI configuration changes are included.

## Goal

Use the existing Rust and TypeScript architecture to obtain the benefits of
expressive types, compile-time generation, content-addressed definitions,
typed effects, discoverable extensions, and dependency-aware development.
Do not introduce a new implementation language, rewrite the application,
or create duplicate registries. Treat language comparisons as inspiration,
not evidence of improved performance.

## Existing foundations and next steps

| Area | Evidence in the reviewed tree | Assessment and next step |
| --- | --- | --- |
| Typed domain logic | [Entity mutation traits](../../crates/entities/entity_mutation/core/src/capability.rs) place access requirements and mutation effects with domain implementations; [layer rules](../../.config/layers.toml) constrain crate dependencies. | Established for entity mutations. BL-03: choose a concrete repeated domain pattern, simplify its types or composition, and compare code and behavior before and after. No broad macro refactor. |
| Compile-time/build-time generation | [Manifest types](../../crates/extensions/extension_manifest/AGENTS.md) generate JSON Schema and TypeScript; [SDK](../../packages/sdk/README.md) generates API types and reference docs; [generated workflow checks](../../tooling/xtask/crates/xtask_workflows/src/workflows/check_generated.rs) compare Rust workflow definitions with outputs. | Established in multiple domains. BL-03 and BL-06: extend existing generators only where duplicate declarations or drift are measured. Keep runtime-discovered capabilities separate from compile-time artifacts. |
| Content-addressed code | [Definition store](../architecture/mcp-surfaces.md#definition-store) and [GraphStore](../../packages/sdk-mcp/scripts/graph-store.ts) already store immutable SHA-256 definitions and revisions, including dependency edges, in a private filesystem-backed object store. [Catalog](../../crates/extensions/extension_catalog/AGENTS.md) has canonical content hashes and immutable package versions. | Partial: SDK definition storage and release integrity are distinct from a general application code database. BL-04: benchmark and extend the existing store only for a demonstrated use case. SQLite is an option, not a required migration. Preserve Git as the source of truth. |
| Effects and permissions | [Entity mutation effects](../../crates/entities/entity_mutation/core/src/capability.rs), [extension capability vocabulary](../../crates/extensions/extension_manifest/src/capability.rs), and [SDK effect registry](../architecture/mcp-surfaces.md#effect-registry) already describe selected actions with typed or reviewed metadata. | Partial across surfaces. BL-05: map their ownership and coverage; use explicit unknown/stale classifications. Descriptive effects are not authorizations; existing domain and host checks remain authoritative. Do not change runtime policy modes in this work. |
| Extension registration | [Contribution types](../../crates/extensions/extension_manifest/src/contribution.rs) describe extension points; [extension service](../../crates/extensions/extensions/AGENTS.md) owns installation state and permission lifecycle; [dispatcher](../../crates/extensions/extensions/src/compose/dispatch.rs) attaches registered handlers. | Existing declaration-driven platform. BL-07: verify install-to-discovery lifecycle for built-ins and workspace-authored extensions separately. A manifest is not executable code and registering a descriptor is not equivalent to loading an arbitrary runtime handler. |
| Agent tool metadata and validation | [SDK MCP generator](../../packages/sdk-mcp/AGENTS.md) builds tools from SDK types and documentation; [validators](../../packages/sdk-mcp/src/validate.ts) use the same schemas; [code mode](../../packages/code-mode-sdk/README.md) checks TypeScript against SDK declarations before execution. | Established for public SDK; extension parity needs verification. BL-06/07: unify descriptor projection where owners agree, expose accurate schemas and actionable validation diagnostics. Only normalize unambiguous representations; do not silently change intent, permissions, target, or cost. |
| Semantic dependency graph | [Capability index](../architecture/mcp-surfaces.md#capability-index), [graph](../../packages/sdk-mcp/scripts/graph.ts), [merge](../../packages/sdk-mcp/scripts/graph-merge.ts), [Rust evidence](../../packages/sdk-mcp/scripts/rust-evidence.ts), [graph trials](../../packages/sdk-mcp/scripts/graph-trials.ts) and crate layer rules already provide static call edges, API links, history, merge, related SDK tests and limited backend evidence. | Partial: resolved SDK calls, not the entire Rust/backend/plugin graph. BL-08: extend coverage incrementally using build metadata, route/operation identifiers, explicit declarations and runtime evidence; keep unresolved edges visible. |
| Incremental CI and preview | [PR CI](../development/ci.md) already documents opt-in checks and path-based selection; [web preview generator](../../tooling/xtask/crates/xtask_workflows/src/workflows/web_preview.rs) builds a PR web preview; [local stack guide](../development/running-locally.md) describes isolated service development. | Source and GitHub workflow registration confirmed. Successful full-stack preview not verified. BL-02: inventory and prove a disposable non-production stack before selecting hosting. BL-09: use dependency evidence for review context and additional checks, retaining conservative broad checks when uncertain. |
| Resource and concurrency scaling | Existing async service architecture and [CI timing approach](../../tooling/xtask/crates/xtask_workflows/src/workflows/pr_ci.rs) supply a starting point. | No workload measurement in BL-01. BL-10: profile representative traffic and concurrency before choosing changes. No claimed throughput multiplier or mandatory Kubernetes migration. |

### Boundaries of the current definition graph

The graph documentation explicitly limits its analysis to resolved SDK calls
and selected test references. Imported types, dynamic dispatch, runtime
conditions, and changes solely in the backend may be outside its evidence.
Do not interpret an empty list as proof of no effects or dependencies.
Source-bearing graph snapshots and detailed reports must remain private.

The intended graph is a read-only development index, not a new source of
authorization. Distinguish declared, statically observed, runtime observed,
and unknown edges. Preserve provenance and revision for each edge. Use
existing stable identifiers, avoid a second graph implementation, and keep
the graph usable without access to production data.

### Questions for the graph pilot

| Question | Existing starting point | Additional evidence needed |
| --- | --- | --- |
| Which operations send data outside the application or modify data? | SDK hints, effect registry, extension capabilities | Backend and extension coverage, conditional and unknown edges |
| Which actions can initiate billable model requests? | Action and capability declarations | Model/billing call relationships and measured usage |
| Which changes affect database schemas, API or SDK? | Route keys, generated schemas, crate graph | Migration-to-query and service-to-client mappings |
| Which tests relate to a changed definition? | SDK graph test links and path filters | Rust and integration coverage, safe fallback for missing edges |
| Which functions consume the most resources? | Existing observability infrastructure | Representative traces/profiles, not static inference |
| Which agents work on related code? | Branch and revision identities | Authorized worktree/PR activity, timestamps and affected definitions |
| Why did an extension request a permission? | Manifest and capability declarations | Traceable descriptor-to-handler-to-effect explanation |

Start with one SDK operation family and its owning backend service. Select
a pilot jointly with the owners. Demonstrate a stable cross-layer identity,
an inspectable explanation and an explicit unresolved relationship, then
evaluate broader coverage. Do not treat graph-selected tests as a complete
replacement for the normal checks.

## BL tracker

All implementation tasks are pending unless explicitly marked otherwise.
P0 is foundational or release-adjacent, P1 is product/developer architecture,
P2 is measurement-driven future scaling. Avoid production changes before the
release and until specifically approved.

| ID | Priority | Status | Deliverable / acceptance criterion |
| --- | --- | --- | --- |
| BL-01 | P0 | Static review complete; review pending | This baseline, evidence links and scoped next steps; unknowns explicitly recorded. |
| BL-02 | P0 | Next, not started | Inventory current preview deployment and local stack; demonstrate a disposable isolated full-stack preview with test data, health checks, bounded resources and reproducible cleanup. No production credentials/data. Hosting decision after inventory and capacity check. |
| BL-03 | P1 | Planned | Identify one high-friction domain workflow; use existing typed Rust and generation patterns; preserve external contracts and verify behavior, build time and complexity before wider adoption. |
| BL-04 | P1 | Planned | Verify definition and package storage coverage; compare existing object store with targeted alternatives only if a measured constraint justifies it. |
| BL-05 | P1 | Planned | Produce an ownership/coverage map for existing effect metadata and one cross-surface descriptor pilot; distinguish unknown effects and keep actual authorization unchanged. |
| BL-06 | P1 | Planned | Extend a proven generator to keep a tool's schema, description and validator consistent from one authoritative declaration; demonstrate a change in generated artifacts. |
| BL-07 | P1 | Planned | Verify eligible extension actions become discoverable with current metadata when enabled and cease to be offered when disabled; preserve lifecycle and authorization checks. |
| BL-08 | P1 | Planned | Extend existing SDK graph with a narrow backend/extension relationship slice, stable identities, evidence and unknown boundaries. Answer pilot impact queries. |
| BL-09 | P1 | Planned | Integrate read-only impact reporting in existing development workflow; compare targeted and baseline checks and retain full/conservative fallback. |
| BL-10 | P2 | Deferred | Establish representative workload/capacity data; decide concurrency or infrastructure changes from measurements. |

BL-02 is independent of the RV pause. BL-03/05/06 can make small independent
changes after owner review. BL-04 and BL-08 share the definition-store
foundation; BL-07 needs a stable descriptor contract, and BL-09 depends on
verified graph coverage. Prefer small upstream-compatible PRs.

## RV tracker (paused)

The existing work stays available for later review. No RV implementation,
merge or follow-up push is part of BL-01.

| ID | Status | Reference |
| --- | --- | --- |
| RV-01 | Initial audit completed | No independently verified report link |
| RV-02 | PR open, focused 10 tests passed | [#38](https://github.com/rox-one/rox/pull/38) |
| RV-03 | PR open, focused 16 tests passed | [#39](https://github.com/rox-one/rox/pull/39) |
| RV-03.1 | Merged, focused 13 tests passed | [#43](https://github.com/rox-one/rox/pull/43) |
| RV-04 | PR open, focused 9 tests passed | [#49](https://github.com/rox-one/rox/pull/49) |
| RV-05 | PR open, focused 13 tests passed | [#51](https://github.com/rox-one/rox/pull/51) |
| RV-06 | Paused | Integrate checks into CI |
| RV-07 | Paused | Performance baseline |
| RV-08 | Paused | Performance regression checks |
| RV-09 | Deferred | Isolated language comparison |
| RV-10 | Paused | Documentation and acceptance |

Recheck PR status, conflicts, tests and full repository validation when
resuming. Counts overlap across independent branches and are not a combined
test run.

## Verification and limitations

BL-01 inspected repository documentation and selected implementation at the
recorded revision. GitHub workflow metadata on 2026-12-28 listed PR CI and
Web Preview as active; their latest three visible runs were skipped. The
Main Tests run metadata was not available via the queried workflow filename.
Registration alone does not demonstrate a working isolated preview or test
gate. No workflow was triggered, no environment was deployed and no live
service or source-bearing graph report was generated. This static review
does not establish coverage counts, end-to-end behavior, performance,
or absence of other implementations.
