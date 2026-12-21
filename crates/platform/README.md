# crates/platform

## What it is

Service plumbing every backend binary shares: configuration and env vars (`rox_config`, `rox_env_var`), queue names, startup and tracing (`rox_entrypoint`, `genai_telemetry`), HTTP middleware and auth extraction, Kafka events and user events, rate limiting, single-flight coalescing and feature flags. No product logic lives here.

Layer: `platform` in [`.config/layers.toml`](../../.config/layers.toml), which
lists what this group may depend on. `cargo x deps` reports edges that break it.

## Crates

| Crate | What it is |
| --- | --- |
| [`auth/decode_jwt`](auth/decode_jwt/AGENTS.md) |  |
| [`auth/rox_auth`](auth/rox_auth/AGENTS.md) | Belongs to shared infrastructure: low-level JWT and internal-credential primitives used across services — decoding Macro API tokens, validating the internal API key, and … |
| [`auth/rox_authorization`](auth/rox_authorization/AGENTS.md) | Belongs to shared infrastructure: transport-independent authorization used by nearly every authenticated service. |
| [`auth/rox_authorization/core`](auth/rox_authorization/core/AGENTS.md) (package `rox_authorization_core`) | Part of `rox_authorization`: the domain: models, ports and services. No I/O. |
| [`auth/rox_authorization/inbound`](auth/rox_authorization/inbound/AGENTS.md) (package `rox_authorization_inbound`) | Part of `rox_authorization`: the inbound adapters: HTTP routes, AI tools, workers and listeners that drive the core. |
| [`auth/rox_authorization/outbound`](auth/rox_authorization/outbound/AGENTS.md) (package `rox_authorization_outbound`) | Part of `rox_authorization`: the outbound adapters behind the core's ports: storage, queues and external clients. |
| [`auth/secret_masking`](auth/secret_masking/AGENTS.md) | Secrets masked out of text: the one masker for the whole repository, over the `shapes.json` table. |
| [`config/datastore_env_vars`](config/datastore_env_vars/AGENTS.md) |  |
| [`config/feature_flags`](config/feature_flags/AGENTS.md) | Shared infrastructure for cross-feature rollout gating: async flag loading for authenticated Macro users or explicit global service contexts; one load returns a stable … |
| [`config/feature_flags/core`](config/feature_flags/core/AGENTS.md) (package `feature_flags_core`) | Part of `feature_flags`: the domain: models, ports and services. No I/O. |
| [`config/feature_flags/outbound`](config/feature_flags/outbound/AGENTS.md) (package `feature_flags_outbound`) | Part of `feature_flags`: the outbound adapters behind the core's ports: storage, queues and external clients. |
| [`config/rox_config`](config/rox_config/AGENTS.md) |  |
| [`config/rox_config_derive`](config/rox_config_derive/AGENTS.md) |  |
| [`config/rox_env`](config/rox_env/AGENTS.md) |  |
| [`config/rox_env_var`](config/rox_env_var/AGENTS.md) |  |
| [`config/remote_env_var`](config/remote_env_var/AGENTS.md) |  |
| [`config/service_urls`](config/service_urls/AGENTS.md) |  |
| [`db/ensure_exists`](db/ensure_exists/AGENTS.md) |  |
| [`db/pg_conflict_retry`](db/pg_conflict_retry/AGENTS.md) | Retries a Postgres transaction the server aborted to break a deadlock or a serialization conflict. |
| [`db/readonly_pool`](db/readonly_pool/AGENTS.md) |  |
| [`db/single_flight`](db/single_flight/AGENTS.md) | Shared infrastructure: lets concurrent callers that ask for the same thing share one piece of running work instead of each starting their own. |
| [`events/broadcast`](events/broadcast/AGENTS.md) |  |
| [`events/event_access`](events/event_access/AGENTS.md) |  |
| [`events/event_stream`](events/event_stream/AGENTS.md) |  |
| [`events/event_stream/core`](events/event_stream/core/) |  |
| [`events/event_stream/inbound`](events/event_stream/inbound/) |  |
| [`events/event_stream/outbound`](events/event_stream/outbound/) |  |
| [`events/kafka_util`](events/kafka_util/AGENTS.md) | Shared environment-aware Kafka transports: plaintext locally, MSK IAM in hosted environments, with trace propagation and typed grouped/ungrouped consumers. |
| [`events/rox_event_broker`](events/rox_event_broker/AGENTS.md) | Belongs to shared infrastructure: a Kafka-backed event broker, ports-and-adapters style, giving services a typed publish/consume API over Macro's event topics. |
| [`events/rox_event_broker/core`](events/rox_event_broker/core/AGENTS.md) (package `rox_event_broker_core`) | Part of `rox_event_broker`: the domain: models, ports and services. No I/O. |
| [`events/rox_event_broker/inbound`](events/rox_event_broker/inbound/AGENTS.md) (package `rox_event_broker_inbound`) | Kafka consumers for typed Macro events. |
| [`events/rox_event_broker/outbound`](events/rox_event_broker/outbound/AGENTS.md) (package `rox_event_broker_outbound`) | Part of `rox_event_broker`: the outbound adapters behind the core's ports: storage, queues and external clients. |
| [`events/rox_event_topics`](events/rox_event_topics/AGENTS.md) |  |
| [`events/rox_queues`](events/rox_queues/AGENTS.md) |  |
| [`events/stream`](events/stream/AGENTS.md) | Shared infrastructure — a Redis Streams abstraction (typed append/read/ack over `entity_kind` payloads) for services that want an ordered, consumer-group event log … |
| [`events/stream/cli`](events/stream/cli/AGENTS.md) |  |
| [`events/stream/core`](events/stream/core/AGENTS.md) (package `stream_core`) | Part of `stream`: the domain: models, ports and services. No I/O. |
| [`events/stream/outbound`](events/stream/outbound/AGENTS.md) (package `stream_outbound`) | Part of `stream`: the outbound adapters behind the core's ports: storage, queues and external clients. |
| [`events/user_events`](events/user_events/AGENTS.md) | Kafka event models for the `macro.users` topic: changes to a user's own profile that other people see, such as a new profile picture. |
| [`http/egress_guard`](http/egress_guard/AGENTS.md) |  |
| [`http/ip_extractor`](http/ip_extractor/AGENTS.md) |  |
| [`http/rox_axum_utils`](http/rox_axum_utils/AGENTS.md) |  |
| [`http/rox_cors`](http/rox_cors/AGENTS.md) |  |
| [`http/rox_middleware`](http/rox_middleware/AGENTS.md) | Belongs to shared infrastructure: a small grab bag of Axum middleware shared by several services, each piece gated behind its own Cargo feature. |
| [`http/rox_rpc`](http/rox_rpc/AGENTS.md) | Typed RPC services: one error model, deadlines, and a gRPC server and client with pinned mTLS, health, reflection, limits and tracing. |
| [`http/rox_rpc_build`](http/rox_rpc_build/AGENTS.md) | The build-script half of `rox_rpc`: compiles a service's `proto/`, generates tonic + prost code and writes its descriptor set. |
| [`http/rox_tower_layers`](http/rox_tower_layers/AGENTS.md) |  |
| [`http/pinned_tls`](http/pinned_tls/AGENTS.md) | Macro computers on Firecracker: mTLS between the control plane and each host agent, both with self-signed certificates. |
| [`http/rate_limit`](http/rate_limit/AGENTS.md) | Part of shared infrastructure. |
| [`http/rate_limit/core`](http/rate_limit/core/AGENTS.md) (package `rate_limit_core`) | Part of `rate_limit`: the domain: models, ports and services. No I/O. |
| [`http/rate_limit/inbound`](http/rate_limit/inbound/AGENTS.md) (package `rate_limit_inbound`) | Part of `rate_limit`: the inbound adapters: HTTP routes, AI tools, workers and listeners that drive the core. |
| [`http/rate_limit/outbound`](http/rate_limit/outbound/AGENTS.md) (package `rate_limit_outbound`) | Part of `rate_limit`: the outbound adapters behind the core's ports: storage, queues and external clients. |
| [`http/upstream_error`](http/upstream_error/AGENTS.md) | Shared classification for failures of third-party services (GitHub, FusionAuth, ...) so they reach clients as 502/503 with a message the user can act on, instead of a … |
| [`rox_entrypoint`](rox_entrypoint/AGENTS.md) | Belongs to shared infrastructure: standardized binary initialization — tracing/logging/OTel setup and graceful shutdown — used as the first thing nearly every Rust … |
| [`serde_utils`](serde_utils/AGENTS.md) |  |
| [`telemetry/agent_correlation`](telemetry/agent_correlation/AGENTS.md) | Attribution of work to the code-mode invocation (agent session) and/or the routine run that caused it. |
| [`telemetry/agent_correlation/core`](telemetry/agent_correlation/core/AGENTS.md) (package `agent_correlation_core`) | Part of `agent_correlation`: the domain: models, ports and services. No I/O. |
| [`telemetry/agent_correlation/inbound`](telemetry/agent_correlation/inbound/AGENTS.md) (package `agent_correlation_inbound`) | Part of `agent_correlation`: the inbound adapters: HTTP routes, AI tools, workers and listeners that drive the core. |
| [`telemetry/agent_correlation/outbound`](telemetry/agent_correlation/outbound/AGENTS.md) (package `agent_correlation_outbound`) | Part of `agent_correlation`: the outbound adapters behind the core's ports: storage, queues and external clients. |
| [`telemetry/genai_telemetry`](telemetry/genai_telemetry/AGENTS.md) | Supports the agent sessions feature's observability: adds `gen_ai.*` content/tool-definition attributes that Datadog LLM Observability needs on top of the structural … |
| [`telemetry/worker_rs_otel`](telemetry/worker_rs_otel/AGENTS.md) | Shared infrastructure for observability — OpenTelemetry tracing support for Cloudflare Workers built with `worker-rs` (used by `services/sync_service`). |
| [`test_visibility`](test_visibility/AGENTS.md) | Belongs to shared infrastructure: `test_visible!`, which widens a core crate's `pub(crate)` item to `#[doc(hidden)] pub` only for its adapter crates' tests (`test-utils`). |

## Recipes

- Add a crate here: create `crates/platform/<name>` with its own `AGENTS.md`
  (from `.agents/templates/AGENTS.md`), add it to the root `members` and run
  `cargo x deps`, which adds its `[workspace.dependencies]` entry once
  something depends on it. Add it to the table above.
