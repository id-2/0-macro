---
pr: 45
title: "feat(integrations): explain every integration before connecting it"
date: 2026-12-27
area: "settings"
crates:
  - "web"
paths:
  - "apps/web/src/features/settings/connections/integrations-view.tsx"
  - "apps/web/tests/functional/integrations-catalog.spec.ts"
severity: user-facing
source: written
---

# Stop the integrations page refetching forever

[#45](https://github.com/rox-one/rox/pull/45).

## Symptom

When `GET /connectors` failed, Settings → Integrations stayed on its skeleton
and sent the request again without end. The retry notice never stayed visible.

## Root cause

Two things rebuilt the list each time the read changed state, and a row inside
the list reads the same query with `refetchOnMount: 'always'`:

- the list was shown only while the read was settled, so the row's own refetch,
  which returns a query without data to pending, unmounted the row;
- the list was the fallback of a keyed `Show` whose condition went between
  `false` and `undefined`. A keyed `Show` compares values, so two different
  falsy values rebuild the fallback.

## Fix

The list stays mounted from the first answer on, and the keyed condition has one
value for "nothing open". Statuses the page could not read show as unknown.

## How it was found

A browser test of the page with a failing server.

## Prevention

`integrations-catalog.spec.ts` serves a failing `/connectors` and expects a
settled page. A keyed `Show` with a fallback worth keeping needs a condition
with a single falsy value.

## Prior art

`userInfoQueryOptions` in `lib/queries/auth/user-info.ts` sets
`retryOnMount: false` for the same loop: a cached error retried on mount reset
the state that kept its reader mounted. Here a retry on mount is wanted, so the
reader is kept mounted instead.
