---
pr: 0
title: "fix(web): return to the sign-in page after sign-out"
date: 2026-12-28
area: "web"
crates:
  - "web"
paths:
  - "apps/web/src/lib/core/constant/servers.test.ts"
  - "apps/web/src/lib/core/constant/servers.ts"
severity: user-facing
source: written
---

# fix(web): return to the sign-in page after sign-out

[#0](https://github.com/macro-inc/macro/pull/0).

## Symptom

Signing out of a site built by the release command opened
`http://localhost:3000/`, an address that does not exist on the user's
computer. The session had already ended.

## Root cause

A deployment behind one public origin is built like a local stack, and
`proxyServers()` always gave `auth-logout` the local FusionAuth port.

## Fix

The local port is used only when the page is on `localhost` or a
`*.localhost` alias. On any other origin the browser goes to `/app/login`.

## How it was found

Signing out in a browser against a built bundle served on the public name.

## Prevention

`servers.test.ts` covers a public origin, `localhost`, and an alias.

## Prior art

None found.
