# agent_inmem

<<<<<<< HEAD
Agent sessions run in-process: the agent side of ACP behind the same contract as
`agent_harness`'s sandboxed containers, so session log, fold and UI code stay
runtime-agnostic. `src/rig_engine.rs` (`RigTurnEngine`) is the composition root;
`outbound/src/manager.rs` (`InMemAgentManager`) owns per-session tasks and idle release.
ACP shapes → `crates/ai/sessions/agent_runtime_protocol`; the session entity → `crates/ai/sessions/agent_session`.
||||||| 969dd62ca1
Agent sessions run in-process: the agent side of ACP behind the same contract as
`agent_harness`'s sandboxed containers, so session log, fold and UI code stay
runtime-agnostic. `src/rig_engine.rs` (`RigTurnEngine`) is the composition root;
`outbound/src/manager.rs` (`InMemAgentManager`) owns per-session tasks and idle release.
ACP shapes → `crates/ai/sessions/agent_runtime_protocol`; the session entity → `crates/ai/sessions/agent_session`. Layers: `core`, `inbound`, `outbound`.
=======
In-process agent sessions behind ACP (`agent_runtime_protocol`) and `agent_session`,
so log, fold, and UI stay runtime-agnostic. `src/rig_engine.rs` (`RigTurnEngine`) is
the composition root; `outbound/src/manager.rs` (`InMemAgentManager`) owns per-session
tasks and idle release. Layers: `core`, `inbound`, `outbound`.
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b

## Checks

- `just rust-test -p agent_inmem_core -p agent_inmem_inbound -p agent_inmem_outbound`
- Prompt cache: `measure_prompt_cache_turns`, `measure_openai_prompt_cache_turns`
  (`inbound/src/rig_engine/measure_prompt_cache.rs`).

## Gotchas

<<<<<<< HEAD
- Idle release needs the rebuilt model context to equal the live one
  (`rebuilds_identically`): a replay change that drifts stops sessions releasing. Replay
  skips presented cards, names tool calls by `_meta.macro.toolName` (not the ACP title)
  and strips a failed turn's failure reply.
- Build turn messages with `to_rig_messages_limited`, never `to_rig_messages`. Results
  over `agent::ToolResultLimit` are cut for the model; `ReadToolResult` pages them.
- Every turn is funded through `fund_turn`; usage rows carry `agent_session_id`.
- Every MCP tool not from `rox_internal` goes through `NativeToolGate::refuse_remote_mcp`.
  Tell the internal server by `RemoteMcpToolSet::server_of`, not the mangled name.
- Tools using account access require `acting_as: requester | owner`; the gate asks for
  owner approval only when that account differs from the requester. Native tools using
  nobody's access still ask the gate. A held approval watches `request_context.cancel`
  (`check_unless_cancelled`), or a stopped turn stays alive.
- Conversation turns run code mode: a catalog without the `mcp__macro_internal__`
  code tools fails the turn (`code_tools_listed`). Keep `NameSearch`, `ContentSearch` and
  `ListEntities` native; `ReadChat` stays out of both runtime catalogs.
- Background sessions with instructions run unseen (`unseen::CodeModeOnly`).
- `rig_engine::system_prompt` holds only stable text, most stable first. Turn docs ride on
  the request that received them (`domain::turn_docs`); never edit or drop an earlier
  request's docs, or the prompt cache misses.
- `auto` is a picker entry, not a model id: `AutoModelSelector` picks per turn; resolve
  capabilities with `models::resolve`.
- Gemini turns replay signature state (`domain/gemini_replay.rs`); missing state replays
  unsigned. The opener skips custom agents with instructions (`opener::NOT_OPENED`), while
  `ROX_NEW_BOT_ID` keeps it.
- A pin waits for a running summary to stop. List new helper models in
  `core/src/processing.rs`.
- Skill routing ranks the last two user messages; routed skills live in
  `skill_session_journal`; agent-bound ones join every prompt.
||||||| 969dd62ca1
- Idle release needs the rebuilt model context to equal the live one
  (`rebuilds_identically`): a replay change that drifts stops sessions releasing. Replay
  skips presented cards, names tool calls by `_meta.macro.toolName` (not the ACP title)
  and strips a failed turn's failure reply.
- Build turn messages with `to_rig_messages_limited`, never `to_rig_messages`. Results
  over `agent::ToolResultLimit` are cut for the model; `ReadToolResult` pages them.
- Every turn is funded through `fund_turn`; usage rows carry `agent_session_id`.
- Every MCP tool not from `rox_internal` goes through `NativeToolGate::refuse_remote_mcp`.
  Tell the internal server by `RemoteMcpToolSet::server_of`, never by the mangled name.
- Tools using account access require `acting_as: requester | owner`; the gate asks for
  owner approval only when that account differs from the requester. Native tools using
  nobody's access still ask the gate. A held approval watches `request_context.cancel`
  (`check_unless_cancelled`), or a stopped turn stays alive.
- Conversation turns always run code mode: a catalog without the `mcp__macro_internal__`
  code tools fails the turn (`code_tools_listed`). Keep `NameSearch`, `ContentSearch` and
  `ListEntities` native; `ReadChat` stays out of both runtime catalogs.
- Background sessions with instructions run unseen (`unseen::CodeModeOnly`: low effort, no
  opener, docs or skills).
- `rig_engine::system_prompt` holds only stable text, most stable first. Turn docs ride on
  the request that received them (`domain::turn_docs`); never edit or drop an earlier
  request's docs, or the whole conversation misses the prompt cache.
- `auto` is a picker entry, not a model id: `AutoModelSelector` picks per turn and falls
  back to the simple model; resolve capabilities with `models::resolve`.
- Gemini turns replay signature state (`domain/gemini_replay.rs`); missing state replays
  unsigned. The opener skips custom agents with instructions (`opener::NOT_OPENED`), while
  Macro's own agent (`ROX_NEW_BOT_ID`) keeps it.
- Skill routing ranks on the last two user messages; loaded skills live in memory
  (`SessionSkills`) and are lost on restart.
=======
- Idle release needs rebuilt context == live (`rebuilds_identically`): replay drift
  blocks release. Replay skips presented cards, names tool calls by
  `_meta.macro.toolName`, and strips failed turns' failure replies.
- Build messages with `to_rig_messages_replaying`, never `to_rig_messages`. Results
  over `agent::ToolResultLimit` are cut; `ReadToolResult` pages them. In-memory
  `HistoryEntry::Rounds` replays rounds/reasoning to the same model; dropping them
  misses the provider cache after that turn.
- Every turn is funded via `fund_turn`; usage rows carry `agent_session_id`.
- Non-`rox_internal` MCP tools go through `NativeToolGate::refuse_remote_mcp`.
  Identify the internal server by `RemoteMcpToolSet::server_of`, never mangled names.
- Account-access tools require `acting_as: requester | owner`; the gate asks owner
  approval only when they differ. Unauthenticated native tools still ask the gate.
  Held approvals watch `request_context.cancel` (`check_unless_cancelled`).
- Conversation turns always run code mode: missing `mcp__macro_internal__` code tools
  fail (`code_tools_listed`). Keep `NameSearch`, `ContentSearch`, `ListEntities`
  native; keep `ReadChat` out of both runtime catalogs.
- Background sessions with instructions run unseen (`unseen::CodeModeOnly`: low
  effort, no opener, docs, or skills).
- `rig_engine::system_prompt` keeps stable text first. Turn docs (`turn_docs`) and
  memory/integration changes (`session_prompt`, frozen at turn 1) ride on their request.
- `auto` is a picker entry (`AutoModelSelector`); resolve capabilities via `models::resolve`.
- Gemini turns replay signature state (`gemini_replay.rs`); missing state replays unsigned.
  Opener skips custom agents with instructions (`opener::NOT_OPENED`); `ROX_NEW_BOT_ID` keeps it.
- Skill routing ranks on the last two user messages (`SessionSkills` is in-memory).
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
- The egress MCP client accepts only the configured egress bases.
- Personal bots: [doc](../../../../docs/architecture/personal-bots.md).
- `AgentExperiments` + `ExperimentResolver` (`core/src/experiments.rs`) is the single
  composition boundary for experimental flags (`subagent-orchestrator`, `auto-skills`),
  resolved per turn in `RigTurnEngine` (zero network in `attach`/`rebuilds_identically`);
  child, unseen, and scoped turns clear `subagent_orchestrator` (scope checked only when ON).
