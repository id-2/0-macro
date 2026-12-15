---
pr: 62
title: "feat(automation): add guarded self-hosted frontend releases"
date: 2026-12-14
area: "automation"
crates:
  - "rox-automation"
  - "rox_rebrand"
  - "web"
paths:
  - "apps/web/src/features/passwords/browser-test/states.browser.e2e.ts"
  - "apps/web/tauri/Cargo.lock"
  - "apps/web/tauri/desktop-cef/Cargo.lock"
  - "docs/agent-guide/passwords.md"
  - "docs/guides/linear-slack-automation.md"
  - "docs/guides/production-rox-one.md"
  - "docs/old-brand-allowlist.md"
  - "nix/cloud-storage.nix"
  - "postmortems/2026/2026-12-14-pr62-guarded-self-hosted-frontend-releases.md"
  - "tooling/rox-automation/README.md"
  - "tooling/rox-automation/rox_automation/frontend_build.py"
  - "tooling/rox-automation/rox_automation/frontend_release.py"
  - "tooling/rox-automation/rox_automation/release.py"
  - "tooling/rox-automation/tests/test_rox_automation.py"
  - "tooling/rox_rebrand/apply.py"
  - "tooling/rox_rebrand/rules.py"
  - "tooling/rox_rebrand/test_rebrand.py"
  - "tooling/rox_verify/test_rox_integrity.py"
severity: ci
source: written
---

# feat(automation): add guarded self-hosted frontend releases

[#62](https://github.com/id-2/0-macro/pull/62).

## Symptom

Native input, browser test layout, old-brand, and rebrand checks failed on a
clean baseline before the release adapter changes. This is a repository gate
failure; no production incident was established.

## Root cause

The codemod renamed native Cargo manifests but did not process Cargo.lock, so
local package identities no longer matched. Its generic identifier rewrite
also treated deployed JWT compatibility claims as internal names: applying it
would duplicate existing fields and remove the legacy claim fallback. A
browser spec referenced a vault fixture absent from the checkout.
The legacy cleanup also assumed every year directory contained imported
postmortems, which would delete a newly authored record before validation.

## Fix

Rewrite local lockfile package names and references without dependency updates,
rejecting ambiguous source or destination names. Preserve JWT compatibility
identifiers only in the parser and local issuer's exact paths and document
those claims in the brand allowlist; authentication source stays unchanged.
Preserve the orphan spec's desktop and phone scenarios as an explicit manual
checklist before removing the non-executable spec.
Keep authored and unknown postmortems byte for byte, including historical code
identifiers. Remove only records whose parsed frontmatter and heading identify
backfilled or enriched upstream imports.

## How it was found

All four failures were reproduced on a separate clean detached checkout of
facf0bd59bbb4b56bfa1be2309dd82aeb6d1c3cf. Comparing the codemod result in memory
exposed the duplicate JWT fields. Lockfile comparisons isolated 21 local-name
and dependency-reference changes across the two native lockfiles.

## Prevention

Codemod regressions cover legacy and dual JWT claims, crate imports outside
the claim exception, idempotency, external dependency preservation, and
ambiguous local package names or occupied rename destinations. Native-input and
browser-layout checker rules are unchanged; JWT allowlist entries are restricted
to two paths. The manual browser checklist is not passing
browser-test evidence. No native compilation or runtime authentication change
was performed for this prerequisite fix.
A complete engine regression retains authored, unknown, and local-import
records unchanged, removes identified legacy imports, and then passes the
idempotency check. Frontmatter source markers are not inferred from body text.

## Prior art

None found. Local postmortems and available Git history were searched for JWT
aliases, claim rewriting, rebrand, Cargo.lock, and native lockfile failures.
History is shallow at 34f841772, so this search cannot exclude earlier fixes
outside the available history.
