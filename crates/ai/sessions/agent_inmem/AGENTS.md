# agent_inmem

Agent sessions run in-process: the agent side of ACP behind the same contract as
`agent_harness`'s sandboxed containers, so session log, fold and UI code stay
runtime-agnostic. `src/rig_engine.rs` (`RigTurnEngine`) is the composition root;
`outbound/src/manager.rs` (`InMemAgentManager`) owns per-session tasks and idle release.
ACP shapes → `crates/ai/sessions/agent_runtime_protocol`; the session entity → `crates/ai/sessions/agent_session`. Layers: `core`, `inbound`, `outbound`.

## Checks

- `cargo test -p agent_inmem_core -p agent_inmem_inbound -p agent_inmem_outbound`
- Prompt cache: `measure_prompt_cache_turns`, `measure_openai_prompt_cache_turns`
  (`outbound/src/rig_engine/measure_prompt_cache.rs`).

## Gotchas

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
- A personal bot's calls, native and remote, also go by its owner's action modes
  (`outbound/src/approval_gate/bots.rs`). Its questions are held with nobody as the
  requester, so they take no standing approval; what its code was refused is asked
  about after `ExecuteCode` ends (`ProgramApprovals`).
- A personal bot is told about itself before every turn (`domain::bot_context`, read by
  `agent_harness_service`'s `bot_turn_context`). What its owner may change any time rides on
  the request that first saw it, as documentation does; only its owner, the fixed rules and
  the memories are in the system prompt. Its turns get no opening line. Never put a model
  name, a secret or a link to a live screen there, and escape every name somebody typed.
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
- Skill routing ranks the last two user messages; routed skills live in
  `skill_session_journal`; agent-bound skills join every prompt.
- The egress MCP client accepts only the configured egress bases.
