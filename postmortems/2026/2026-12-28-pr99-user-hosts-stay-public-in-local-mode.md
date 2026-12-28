---
pr: 99
title: "fix(egress): keep user-chosen hosts off internal addresses on a public server in local mode"
date: 2026-12-28
area: "egress"
crates:
  - "public_address"
  - "agent_egress_core"
  - "agent_egress_outbound"
  - "integration_catalog"
  - "agent_harness_service"
  - "document_storage_service"
paths:
  - "crates/platform/http/public_address/src/lib.rs"
  - "crates/ai/sessions/agent_egress/core/src/model.rs"
  - "crates/ai/sessions/agent_egress/core/src/service.rs"
  - "crates/ai/sessions/agent_egress/outbound/src/actor_mcp.rs"
  - "crates/ai/sessions/agent_egress/outbound/src/forwarder.rs"
  - "crates/integrations/integration_catalog/src/composition.rs"
  - "services/agent_harness_service/src/lib.rs"
  - "services/document_storage_service/src/server.rs"
severity: user-facing
source: written
---

# fix(egress): keep user-chosen hosts off internal addresses on a public server in local mode

## Symptom

On a self-hosted server open to the internet that runs `ENVIRONMENT=local`, a
signed-in user could add an MCP server or a webhook whose URL names an internal
address: another service on the Docker network, or instance metadata.

## Root cause

`AddressPolicy::for_environment` and the webhook endpoint policy both read
"local" as "a developer's own machine" and allow any address there. The
self-hosted guide runs a public site in that same mode.

## Fix

`USER_HOSTS_PUBLIC_ONLY=true` makes both follow the deployed rule: only public
addresses, HTTPS webhooks. The setting only tightens; unset keeps a developer's
stack as it was, and a value other than `true` or `false` stops startup. The
stack's own MCP and preview services are on the internal network by design, so
calls to those configured URLs carry a mark that only the egress service sets,
and skip the address check.

## How it was found

Code reading of what `ENVIRONMENT=local` changes at run time.

## Prevention

Tests cover the setting in every environment, a refused mistyped value, the
mark on the stack's own service alone, both MCP clients refusing a user's
server at an address where they reach the stack's own, and the webhook policy.

## Prior art

- [#718](2026-12-10-pr718-module-egress-provider-hosts.md): module fetches
  reached internal services by a name or address the check did not cover.
