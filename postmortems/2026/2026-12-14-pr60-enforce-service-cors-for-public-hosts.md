---
pr: 60
title: "fix(proxy): enforce service CORS for public hosts"
date: 2026-12-14
area: "proxy"
crates:
  - "xtask_local"
  - "rox_cors"
  - "sync_service"
  - "ai_editing_service"
paths:
  - "crates/platform/http/rox_cors/src/lib.rs"
  - "crates/platform/http/rox_cors/src/test.rs"
  - "docs/development/running-locally.md"
  - "docs/guides/production-rox-one.md"
  - "services/ai_editing_service/src/index.ts"
  - "services/sync_service/src/inbound/cors.rs"
  - "services/sync_service/tests/cors.test.ts"
  - "tooling/xtask/crates/xtask_local/src/local/proxy.rs"
  - "tooling/xtask/crates/xtask_local/src/local/proxy/test.rs"
  - "postmortems/2026/2026-12-14-pr60-enforce-service-cors-for-public-hosts.md"
severity: user-facing
source: written
---

# fix(proxy): enforce service CORS for public hosts

[#60](https://github.com/id-2/0-macro/pull/60).

## Symptom

A self-hosted stack exposed through a public hostname reflected an unrelated browser Origin with credentialed CORS. Native clients using the HTTPS Tauri origin also depended on the proxy overlay to cover their HTTPS Tauri origin.

## Root cause

Local mode selected a site-wide CORS override without checking the request Host. Its deferred response headers replaced the service's origin decision, and its preflight handler ran before that service. The shared backend and Worker allowlists omitted origins already used by native clients. The sync route also rewrote every Origin to localhost, which the overlay had hidden from browser callers.

## Fix

Restrict the permissive overlay and preflight shortcut to loopback request hosts. Preserve the upstream CORS policy for public cross-origin requests, normalize sync only for loopback or exact same-origin requests, and align the existing native origins across Rust and Worker policies. Document preservation of the external Host and deployment of the service allowlists before the proxy.

## How it was found

An unauthenticated health response reflected an unrelated synthetic Origin. Source inspection identified the local Caddy overlay. A loopback-only test with real Caddy reproduced the original behavior. Independent review caught the separate sync rewrite dependency, and a dedicated HTTP/HTTPS/computer-gateway matrix verified its correction.

## Prevention

The real-Caddy checks covered public, native, loopback, preflight, opaque, lookalike, forwarded-host and sync same-origin cases. Existing Rust and sync middleware tests now include all three native origins; a focused Hono check verified the AI-editing policy without invoking an AI endpoint. The Caddy check remains an external verification artifact because repository CI does not currently provide a Caddy test harness; no claim is made that CI automatically protects that integration boundary. Deployment guidance adds a cookie-free negative-origin health probe.

## Prior art

- [Single frontend origin](https://github.com/id-2/0-macro/commit/5da774bab794c6c4d22a27bebbfdd31dd88fcd9d): preserve same-origin routing so remote development does not need an unconditional CORS override.
- [Tailscale hostname support](https://github.com/id-2/0-macro/commit/38095217d442bedb19867b73521c0445bb082feb): preserve the original remote hostname rather than rewriting it to loopback.
