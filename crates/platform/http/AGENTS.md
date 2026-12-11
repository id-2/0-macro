# crates/platform/http

HTTP plumbing: Axum helpers and middleware (`rox_axum_utils`,
`rox_middleware`, `rox_tower_layers`, `rox_cors`), client IP extraction,
the shared upstream error type, the egress guard, pinned TLS, typed RPC services (`rox_rpc`, and `rox_rpc_build` for their build scripts), and rate limiting.

Crates: [`egress_guard`](egress_guard/AGENTS.md), [`ip_extractor`](ip_extractor/AGENTS.md), [`rox_axum_utils`](rox_axum_utils/AGENTS.md), [`rox_cors`](rox_cors/AGENTS.md), [`rox_middleware`](rox_middleware/AGENTS.md), [`rox_rpc`](rox_rpc/AGENTS.md), [`rox_rpc_build`](rox_rpc_build/AGENTS.md), [`rox_tower_layers`](rox_tower_layers/AGENTS.md), [`pinned_tls`](pinned_tls/AGENTS.md), [`rate_limit`](rate_limit/AGENTS.md), [`upstream_error`](upstream_error/AGENTS.md).

Group notes and the full crate table: [`../README.md`](../README.md).
