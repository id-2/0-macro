---
pr: 83
title: "fix(extensions): load an expired test catalog in local environments"
date: 2026-12-16
area: "extensions"
crates:
  - "extensions"
paths:
  - "crates/extensions/extensions/src/compose/catalog_loader.rs"
  - "crates/extensions/extensions/src/outbound/caller_rights_pg.rs"
  - "crates/extensions/extensions/src/outbound/curator_queue_pg.rs"
  - "postmortems/2026/2026-12-16-pr83-load-expired-test-catalog-locally.md"
severity: internal
source: written
---

# fix(extensions): load an expired test catalog in local environments

[#83](https://github.com/id-2/0-macro/pull/83).

## Symptom

From 2026-12-18T05:57:19Z `document_storage_service` would refuse to start in a
local environment, with `document expired` for the extensions catalog.

## Root cause

The committed test catalog is signed for a fixed period (7 days for
`revocations.json`, 30 for `index.json`) and nothing re-signs it. The loader
enforced expiry for the `test` trust domain too, and the service treats a
catalog error as fatal in a local environment.

## Fix

When the test domain is allowed and expiry is the only failure, the loader logs
a warning and repeats the full verification just before the expiry date.
Signature, digest and structure checks still apply, and production documents
still expire.

## How it was found

Code reading, before the date passed.

## Prevention

`expired_test_catalog_still_loads_locally` loads the committed catalog at a date
after both documents expire. The crate's tests did not compile because of wrong
relative migration paths, so those are corrected too.

## Prior art

None found.
