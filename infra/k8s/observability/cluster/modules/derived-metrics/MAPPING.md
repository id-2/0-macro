# Derived metrics: Datadog to Mimir

Generated from `modules/derived-metrics/*.nix` by `nix run .#render`; edit those.
To use the mapping from Nix, import `spans.nix` and `logs.nix`: each entry of
their `metrics` has the Datadog `name`, the Mimir `metric`, its `kind` and
`labels` (Datadog tag to Mimir label).

Rules:

- Dots become underscores, in metric names and in tags. A metric name's
  `macro.` prefix becomes `rox_`. `env` is
  `deployment_environment`; tag values are unchanged (Datadog lowercases them,
  Mimir doesn't). A span or record without the tag has no such label (Datadog:
  `N/A`).
- Durations (`@duration`) are in seconds and end in `_seconds`; a Datadog
  threshold on one is in nanoseconds (`ml_obs.*`: seconds). Fields that were already in milliseconds
  or bytes stay so.
- `tool` is a plain name or `other`: some agent harnesses put a whole
  command in it. Datadog keeps that; here `other` is every call whose tool
  name is missing or not plain (ingest removes the ones that aren't).
- `job="derived-metrics"` and `instance` (which of the two replicas counted) are
  on every series: always aggregate them away.

## Translating a query

A series holds one sample per 30 s in which something happened: what happened
in those 30 s (OpenTelemetry delta temporality). Windows are summed with
`sum_over_time`. `rate` and `increase` expect counters and give wrong numbers.

| Datadog | PromQL |
| --- | --- |
| `sum:COUNT{env:prod} by {tool}.as_count()` over 1h | `sum by (tool) (sum_over_time(COUNT{deployment_environment="prod"}[1h]))` |
| `count:DIST{...}` over 1h | `histogram_count(sum(sum_over_time(DIST{...}[1h])))` |
| `sum:DIST{...}` over 1h | `histogram_sum(sum(sum_over_time(DIST{...}[1h])))` |
| `avg:DIST{...}` over 1h | `histogram_avg(sum(sum_over_time(DIST{...}[1h])))` |
| `p95:DIST{...} by {model}` over 1h | `histogram_quantile(0.95, sum by (model) (sum_over_time(DIST{...}[1h])))` |
| `max:DIST{...}`, `min:DIST{...}` | `histogram_quantile(1, ...)`, `histogram_quantile(0, ...)` |

Distributions are native histograms: no `_bucket`, `_sum` or `_count` series.
Counts, sums and averages are exact; quantiles, minimum and maximum are within a
bucket (a few percent, up to 20 % where one series mixes values a hundred
thousand apart; Datadog's sketches are within 1 %).
Nothing happening means no sample: an ungrouped query that has to give zero needs
`or vector(0)`; a grouped one has no series for a group where nothing happened.

Metrics of production services need those services to send to Grafana: until one
does, its metrics have no `deployment_environment="prod"`.

## From spans

- `ml_obs.*` are Datadog's LLM Observability metrics for model calls (its
  `span_kind:llm`), by any service; its `ml_app` is `service`. Agents, tools and
  workflows are the `macro.agent.*` metrics. The model is the one that answered,
  or else the one asked for. AI editing marks each of its steps as a model call,
  so those last until the step's tools are done and have no model.
- For `ml_obs.span.llm.total.cost` (in nanodollars, estimated from spans) there is
  `macro.ai.usage.cost_usd`: in dollars, of the usage the services price and log.
- `macro.genai.chat.time_to_first_chunk_ms` isn't in Datadog.
- `macro.error_tracking.events` (here and from logs) isn't a Datadog metric: it
  is Error Tracking's issues, one sample per error span or error log record
  (`errors.nix`). Read it through the `macro:error_tracking_events:*` recorded
  series.

| Datadog | Mimir | Kind | Unit | Labels |
| --- | --- | --- | --- | --- |
| `macro.agent.chat.cache_read_tokens` | `rox_agent_chat_cache_read_tokens` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.cache_write_tokens` | `rox_agent_chat_cache_write_tokens` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.input_tokens` | `rox_agent_chat_input_tokens` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.prompt.connected_integrations.bytes` | `rox_agent_chat_prompt_connected_integrations_bytes` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.prompt.history.bytes` | `rox_agent_chat_prompt_history_bytes` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.prompt.identity.bytes` | `rox_agent_chat_prompt_identity_bytes` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.prompt.memory.bytes` | `rox_agent_chat_prompt_memory_bytes` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.prompt.model_id.bytes` | `rox_agent_chat_prompt_model_id_bytes` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.prompt.opener_note.bytes` | `rox_agent_chat_prompt_opener_note_bytes` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.prompt.preamble.bytes` | `rox_agent_chat_prompt_preamble_bytes` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.prompt.rox_prompt.bytes` | `rox_agent_chat_prompt_rox_prompt_bytes` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.prompt.sdk_docs.bytes` | `rox_agent_chat_prompt_sdk_docs_bytes` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.prompt.session_instructions.bytes` | `rox_agent_chat_prompt_session_instructions_bytes` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.prompt.session_note.bytes` | `rox_agent_chat_prompt_session_note_bytes` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.prompt.tool_results.bytes` | `rox_agent_chat_prompt_tool_results_bytes` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.prompt.tools.eager.bytes` | `rox_agent_chat_prompt_tools_eager_bytes` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.chat.prompt.tools.loaded.bytes` | `rox_agent_chat_prompt_tools_loaded_bytes` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.agent.tool.calls` | `rox_agent_tool_calls` | count |  | `env` → `deployment_environment`, `tool` |
| `macro.agent.tool.errors` | `rox_agent_tool_errors` | count |  | `env` → `deployment_environment`, `tool` |
| `macro.agent.tool.result_bytes` | `rox_agent_tool_result_bytes` | distribution |  | `env` → `deployment_environment`, `tool` |
| `macro.agent.tool.results_cut` | `rox_agent_tool_results_cut` | count |  | `env` → `deployment_environment`, `tool` |
| `macro.agent.turn.code_executions` | `rox_agent_turn_code_executions` | distribution |  | `env` → `deployment_environment` |
| `macro.agent.turn.code_failures` | `rox_agent_turn_code_failures` | distribution |  | `env` → `deployment_environment` |
| `macro.agent.turn.compaction_wait_ms` | `rox_agent_turn_compaction_wait_ms` | distribution |  | `env` → `deployment_environment` |
| `macro.agent.turn.duration` | `rox_agent_turn_duration_seconds` | distribution | seconds, not nanoseconds | `env` → `deployment_environment`, `model` |
| `macro.agent.turn.model_calls` | `rox_agent_turn_model_calls` | distribution |  | `env` → `deployment_environment`, `model` |
| `macro.agent_harness.runtime_reattach` | `rox_agent_harness_runtime_reattach` | count |  | `env` → `deployment_environment`, `harness` |
| `macro.agent_harness.runtime_reattach.eager` | `rox_agent_harness_runtime_reattach_eager` | distribution |  | `env` → `deployment_environment`, `harness` |
| `macro.agent_harness.runtime_reattach.failures` | `rox_agent_harness_runtime_reattach_failures` | distribution |  | `env` → `deployment_environment`, `harness` |
| `macro.agent_harness.runtime_reattach.lazy` | `rox_agent_harness_runtime_reattach_lazy` | distribution |  | `env` → `deployment_environment`, `harness` |
| `macro.agent_harness.runtime_reattach.sessions` | `rox_agent_harness_runtime_reattach_sessions` | distribution |  | `env` → `deployment_environment`, `harness` |
| `macro.agent_harness.runtime_reattach.skipped` | `rox_agent_harness_runtime_reattach_skipped` | distribution |  | `env` → `deployment_environment`, `harness` |
| `macro.agent_harness.runtime_reattach.with_sessions` | `rox_agent_harness_runtime_reattach_with_sessions` | count |  | `env` → `deployment_environment`, `harness` |
| `macro.ai.editing.provider_account_unavailable` | `rox_ai_editing_provider_account_unavailable` | count |  | `env` → `deployment_environment`, `provider`, `reason` |
| `macro.error_tracking.events` | `rox_error_tracking_events` | count |  | `env` → `deployment_environment`, `error_type`, `issue`, `message`, `operation`, `search`, `service`, `source` |
| `macro.firecracker.restore.duration` | `rox_firecracker_restore_duration_seconds` | distribution | seconds, not nanoseconds | `env` → `deployment_environment`, `host`, `source` |
| `macro.genai.chat.time_to_first_chunk_ms` | `rox_genai_chat_time_to_first_chunk_ms` | distribution |  | `env` → `deployment_environment`, `model_name`, `model_provider`, `service` |
| `macro.outlook.graph_request` | `rox_outlook_graph_request_seconds` | distribution | seconds, not nanoseconds | `env` → `deployment_environment`, `http.status_code` → `http_status_code`, `outlook.throttle_origin` → `outlook_throttle_origin` |
| `macro.outlook.notification_lag` | `rox_outlook_notification_lag` | distribution |  | `env` → `deployment_environment`, `outlook.outcome` → `outlook_outcome` |
| `macro.outlook.sync` | `rox_outlook_sync` | count |  | `env` → `deployment_environment`, `outlook.defer_reason` → `outlook_defer_reason`, `outlook.outcome` → `outlook_outcome`, `resource_name` |
| `macro.outlook.token.acquire` | `rox_outlook_token_acquire` | count |  | `env` → `deployment_environment`, `http.status_code` → `http_status_code`, `outlook.outcome` → `outlook_outcome`, `outlook.token_cache` → `outlook_token_cache` |
| `macro.web.flow.blocking_ms` | `rox_web_flow_blocking_ms` | distribution |  | `app.platform` → `app_platform`, `env` → `deployment_environment`, `flow.kind` → `flow_kind`, `os.type` → `os_type`, `resource_name` |
| `macro.web.flow.elapsed_ms` | `rox_web_flow_elapsed_ms` | distribution |  | `app.platform` → `app_platform`, `env` → `deployment_environment`, `flow.kind` → `flow_kind`, `os.type` → `os_type`, `resource_name`, `route.id` → `route_id`, `ui.outcome` → `ui_outcome` |
| `macro.web.graphql.body_ms` | `rox_web_graphql_body_ms` | distribution |  | `app.platform` → `app_platform`, `env` → `deployment_environment`, `os.type` → `os_type`, `resource_name` |
| `macro.web.http.body_ms` | `rox_web_http_body_ms` | distribution |  | `app.platform` → `app_platform`, `env` → `deployment_environment`, `os.type` → `os_type`, `resource_name` |
| `macro.web.phase.duration` | `rox_web_phase_duration_seconds` | distribution | seconds, not nanoseconds | `app.platform` → `app_platform`, `env` → `deployment_environment`, `flow.root` → `flow_root`, `os.type` → `os_type`, `resource_name` |
| `macro.web.runtime.blocking_ms` | `rox_web_runtime_blocking_ms` | distribution |  | `app.platform` → `app_platform`, `app.runtime` → `app_runtime`, `env` → `deployment_environment`, `os.type` → `os_type`, `resource_name` |
| `macro.web.runtime.js_heap_used_bytes` | `rox_web_runtime_js_heap_used_bytes` | distribution |  | `app.platform` → `app_platform`, `app.runtime` → `app_runtime`, `env` → `deployment_environment`, `os.type` → `os_type`, `resource_name` |
| `macro.web.typing.event_duration_p95_ms` | `rox_web_typing_event_duration_p95_ms` | distribution |  | `app.platform` → `app_platform`, `env` → `deployment_environment`, `os.type` → `os_type`, `resource_name`, `typing.surface` → `typing_surface` |
| `macro.web.view.duration` | `rox_web_view_duration_seconds` | distribution | seconds, not nanoseconds | `app.platform` → `app_platform`, `env` → `deployment_environment`, `os.type` → `os_type`, `resource_name`, `route.id` → `route_id` |
| `ml_obs.span.duration` | `ml_obs_span_duration_seconds` | distribution | seconds | `env` → `deployment_environment`, `model_name`, `model_provider`, `service` |
| `ml_obs.span.error` | `ml_obs_span_error` | count |  | `env` → `deployment_environment`, `model_name`, `model_provider`, `service` |
| `ml_obs.span.llm.input.cache_read.tokens` | `ml_obs_span_llm_input_cache_read_tokens` | distribution |  | `env` → `deployment_environment`, `model_name`, `model_provider`, `service` |
| `ml_obs.span.llm.input.cache_write.tokens` | `ml_obs_span_llm_input_cache_write_tokens` | distribution |  | `env` → `deployment_environment`, `model_name`, `model_provider`, `service` |
| `ml_obs.span.llm.input.tokens` | `ml_obs_span_llm_input_tokens` | distribution |  | `env` → `deployment_environment`, `model_name`, `model_provider`, `service` |
| `ml_obs.span.llm.output.tokens` | `ml_obs_span_llm_output_tokens` | distribution |  | `env` → `deployment_environment`, `model_name`, `model_provider`, `service` |

## From logs

Computed from the log records ingest receives, before Loki.

- Datadog's `status` is the record's `level` field by its first letters, or else
  its OpenTelemetry severity; `status:error` is neither critical nor fatal. A
  phrase in a definition matches anywhere in the message, in any case, as
  whole words.
- `service` is the OpenTelemetry service name, without the environment Datadog
  has in some (`email-service-pubsub-workers-prod`).
- `macro.logs.errors` counts prod only in Datadog and has no `env` there; here it
  counts every environment, by `deployment_environment`: a ported monitor needs
  `deployment_environment="prod"`.
- `TimeToFirstToken` and `TimeToSendRequest` read the log field `metric`.
  Datadog's, made in its UI, read `event`, which nothing sets any more, so they
  are empty there.

| Datadog | Mimir | Kind | Unit | Labels |
| --- | --- | --- | --- | --- |
| `TimeToFirstToken` | `TimeToFirstToken` | distribution |  | `env` → `deployment_environment`, `model_name` |
| `TimeToSendRequest` | `TimeToSendRequest` | distribution |  | `env` → `deployment_environment`, `model_name` |
| `macro.agent_harness.runtime_starvation` | `rox_agent_harness_runtime_starvation` | count |  | `env` → `deployment_environment` |
| `macro.ai.provider_account_unavailable` | `rox_ai_provider_account_unavailable` | count |  | `env` → `deployment_environment`, `provider`, `reason`, `service` |
| `macro.ai.usage.cost_usd` | `rox_ai_usage_cost_usd` | distribution |  | `env` → `deployment_environment`, `provider` |
| `macro.error_tracking.events` | `rox_error_tracking_events` | count |  | `env` → `deployment_environment`, `error_type`, `issue`, `message`, `operation`, `search`, `service`, `source` |
| `macro.logs.errors` | `rox_logs_errors` | count |  | `env` → `deployment_environment`, `service` |
| `macro.outlook.mailbox.abandoned` | `rox_outlook_mailbox_abandoned` | distribution |  | `env` → `deployment_environment`, `link_id`, `needs_reauth`, `sync_active` |
| `macro.outlook.mailbox.import_round_wait_seconds` | `rox_outlook_mailbox_import_round_wait_seconds` | distribution |  | `env` → `deployment_environment`, `link_id`, `needs_reauth`, `sync_active` |
| `macro.outlook.mailbox.imported_5m` | `rox_outlook_mailbox_imported_5m` | distribution |  | `env` → `deployment_environment`, `link_id`, `needs_reauth`, `sync_active` |
| `macro.outlook.mailbox.oldest_waiting_seconds` | `rox_outlook_mailbox_oldest_waiting_seconds` | distribution |  | `env` → `deployment_environment`, `link_id`, `needs_reauth`, `sync_active` |
| `macro.outlook.mailbox.parked` | `rox_outlook_mailbox_parked` | distribution |  | `env` → `deployment_environment`, `link_id`, `needs_reauth`, `sync_active` |
| `macro.outlook.mailbox.parked_until_max_seconds` | `rox_outlook_mailbox_parked_until_max_seconds` | distribution |  | `env` → `deployment_environment`, `link_id`, `needs_reauth`, `sync_active` |
| `macro.outlook.mailbox.queued` | `rox_outlook_mailbox_queued` | distribution |  | `env` → `deployment_environment`, `link_id`, `needs_reauth`, `sync_active` |
| `macro.outlook.mailbox.seconds_since_last_import` | `rox_outlook_mailbox_seconds_since_last_import` | distribution |  | `env` → `deployment_environment`, `link_id`, `needs_reauth`, `sync_active` |
| `macro.routine_suggestions.dismissed` | `rox_routine_suggestions_dismissed` | count |  | `env` → `deployment_environment`, `from`, `kind`, `surface` |
| `macro.routine_suggestions.duration_ms` | `rox_routine_suggestions_duration_ms` | distribution |  | `env` → `deployment_environment`, `outcome` |
| `macro.routine_suggestions.first_ms` | `rox_routine_suggestions_first_ms` | distribution |  | `env` → `deployment_environment`, `outcome` |
| `macro.routine_suggestions.generation` | `rox_routine_suggestions_generation` | count |  | `env` → `deployment_environment`, `outcome` |
| `macro.routine_suggestions.saved` | `rox_routine_suggestions_saved` | count |  | `env` → `deployment_environment`, `from`, `kind`, `surface` |
| `macro.routine_suggestions.suggested` | `rox_routine_suggestions_suggested` | count |  | `env` → `deployment_environment`, `kind`, `ok`, `surface` |
| `macro.routine_suggestions.surface` | `rox_routine_suggestions_surface` | count |  | `env` → `deployment_environment`, `filled`, `surface` |
| `macro.routine_suggestions.surfaces_filled` | `rox_routine_suggestions_surfaces_filled` | distribution |  | `env` → `deployment_environment`, `outcome` |
