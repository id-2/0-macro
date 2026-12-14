---
pr: 58
title: "fix(sdk): align trusted publishing and release reporting"
date: 2026-12-14
area: "sdk"
crates:
  - "sdk"
  - "xtask_workflows"
paths:
  - ".github/workflows/pr-ci.yml"
  - ".github/workflows/publish-sdk.yml"
  - ".github/workflows/release-sdk.yml"
  - ".github/workflows/sdk-check.yml"
  - "apps/web/tauri/Cargo.lock"
  - "apps/web/tauri/desktop-cef/Cargo.lock"
  - "packages/sdk/README.md"
  - "packages/sdk/RELEASING.md"
  - "packages/sdk/package.json"
  - "tooling/rox_rebrand/AGENTS.md"
  - "tooling/rox_rebrand/apply.py"
  - "tooling/rox_rebrand/test_rebrand.py"
  - "tooling/xtask/crates/xtask_workflows/src/workflows/pr_ci.rs"
  - "tooling/xtask/crates/xtask_workflows/src/workflows/publish_sdk.rs"
  - "tooling/xtask/crates/xtask_workflows/src/workflows/publish_sdk/test.rs"
  - "tooling/xtask/crates/xtask_workflows/src/workflows/release_sdk.rs"
  - "tooling/xtask/crates/xtask_workflows/src/workflows/release_sdk/test.rs"
  - "tooling/xtask/crates/xtask_workflows/src/workflows/sdk_check.rs"
  - "tooling/xtask/crates/xtask_workflows/src/workflows/sdk_check/test.rs"
  - "postmortems/2026/2026-12-14-pr58-sdk-publishing-guards.md"
severity: ci
source: written
---

# fix(sdk): align trusted publishing and release reporting

[PR #58](https://github.com/id-2/0-macro/pull/58).

## Symptom

The release summary could say that a package was published even when the publication step failed. Tag recovery did not use the main release policy and omitted the dist-tag required for prereleases by npm 11. The SDK metadata still named the upstream repository, and PR package validation inherited unused secrets. No incorrect registry publication or secret disclosure was observed.

Follow-up validation found stale local package identities in the native lockfile. Applying the fork transform would also delete newly authored postmortems along with upstream historical records.

## Root cause

The always-running summary trusted the resolver's intended release flag without inspecting step outcomes. The recovery workflow duplicated publication setup without the shared resolver and used a separate concurrency group. Fork repository metadata had not been updated, and the SDK reusable-workflow caller inherited secrets despite requiring none.

The transform excluded lockfiles from its text inputs and selected postmortems for deletion by year-directory shape, without establishing their repository provenance.

## Fix

Both publishers now use the existing resolver, explicit dist-tag, and one non-cancelling concurrency group. The summary distinguishes unresolved state, no-op, unconfirmed publication, and a successful publication with an unconfirmed tag. Repository metadata identifies `id-2/0-macro`; SDK PR checks use read-only repository permissions and no inherited secrets. Package version remains unchanged.

The transform now rewrites only local Cargo package identities and matching dependency edges, preserving external packages, versions, source URLs and checksums. Upstream postmortem removal requires a primary upstream PR link matching the frontmatter; authored records, prior-art citations and ambiguous files are preserved.

## How it was found

A source audit at `a275efed6856b7d3b6680d6e8e8edf07a024b40d` compared the generated workflows, their Rust definitions, and public npm metadata. Regression tests executed the actual generated summary shell with failed publication and tagging outcomes. All four new regressions failed against the original workflow definitions.

## Prevention

Workflow tests now exercise summary failure states, equal publication concurrency groups, recovery resolver/dist-tag wiring, and secretless PR checks. Existing SDK release-policy tests cover no-op, downgrade rejection, numeric version ordering, and prereleases. All four affected workflow files were produced by the real Rust generator; unrelated transformed outputs were byte-identical to the baseline. Transform regressions cover external package and authored-record preservation, dependency disambiguation, check-only behavior and idempotence. The existing unregistered-workflow failure remains a separate validation blocker.

## Prior art

- Commit `86bd002893d110d0c70713c18f10dcb70914c79f` introduced publication on merge with the shared SDK version resolver; the fix reuses that policy.
- [PR #54](https://github.com/id-2/0-macro/pull/54) preserved manual deployment entry points and workflow contracts in the Rox transform. Those deployment workflows remain unchanged.
- [PR #9](https://github.com/id-2/0-macro/pull/9) introduced the deterministic fork transform. Its upstream-history cleanup selected all year directories, which also contain later authored records.
- No earlier matching SDK publication postmortem was found in the local postmortem search.
