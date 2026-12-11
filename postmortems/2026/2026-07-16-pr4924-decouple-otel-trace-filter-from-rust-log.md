---
pr: 4924
title: "fix(rox_entrypoint): decouple otel trace filter from RUST_LOG"
date: 2026-07-16
area: "rox_entrypoint"
crates:
  - "rox_entrypoint"
paths:
  - "crates/rox_entrypoint/src/lib.rs"
severity: user-facing
source: enriched
---

# fix(rox_entrypoint): decouple otel trace filter from RUST_LOG

[#4924](https://github.com/macro-inc/macro/pull/4924), merged 2026-07-16.

## Symptom

Cloud storage APM traces disappeared after log filtering was lowered to warnings.

## Root cause

`rox_entrypoint` attached the `RUST_LOG` filter at the registry, so INFO instrument spans were dropped before reaching the OpenTelemetry exporter.

## Fix

`crates/rox_entrypoint/src/lib.rs` applies log and span filters on separate layers. The exporter uses the optional `OTEL_TRACE_FILTER` and defaults to INFO.

## How it was found

The PR body records the trace loss after changing log verbosity.

## Prevention

No new regression test added.

## Prior art

None found.
