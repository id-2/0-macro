//! Server-side modules for all 47 server-backed Rox extensions (K2, K3, B5A..B5F2).
//!
//! The remaining 3 of the 50 curated catalog extensions (`rox.team-tasks`,
//! `rox.theme-check`, `rox.chat-styling`) are web-only and live exclusively under
//! `apps/web/src/extensions/<id>/`.
//!
//! Generated and reconciled by M6-Integrator-Reconciler (0 module collisions).

/// Generated static registry mapping every server-backed package to its module and handlers.
pub mod entries;

// Shared internal adapters and test harnesses used across batches.
pub mod executor_adapters;
pub mod mcp_contract_server;
pub mod provider_cli;

// 47 server-backed catalog extension modules.
pub mod action_review;
pub mod activity_board;
pub mod agent_browser;
pub mod agent_graph;
pub mod agent_session_inspector;
pub mod agent_terminals;
pub mod agent_traces;
pub mod catalog_sources;
pub mod computer_control;
pub mod connections_manager;
pub mod connector_dingtalk;
pub mod connector_feishu;
pub mod connector_tencent_meeting;
pub mod connector_wecom;
pub mod conversation_groups;
pub mod conversation_titles;
pub mod deepseek_chat_import;
pub mod external_taskboard;
pub mod git_worktrees;
pub mod github_agent;
pub mod gitlab_merge_requests;
pub mod im_bots;
pub mod interactive_answers;
pub mod linear;
pub mod machine_files;
pub mod notion;
pub mod open_design;
pub mod office_readonly;
pub mod project_memory;
pub mod provider_limits;
pub mod ralph_loops;
pub mod read_aloud;
pub mod russian_glossary;
pub mod session_collab;
pub mod session_environment;
pub mod session_handoff;
pub mod session_resume;
pub mod session_search;
pub mod shared_notes;
pub mod side_chat;
pub mod specialists;
pub mod subagent_claude_code;
pub mod subagent_codex;
pub mod tencent_docs;
pub mod voice_input;
pub mod work_cost;
pub mod work_progress;
pub mod workspace_editor;

pub use entries::{SERVER_ENTRIES, ServerEntry, find_server_entry};
