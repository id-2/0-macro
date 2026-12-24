//! Server-side modules for all 82 server-backed Rox extensions (Wave 0 + Wave 1 + Wave 2).
//!
//!
//! Generated and reconciled across Waves 0-2 (0 module collisions).

/// Generated static registry mapping every server-backed package to its module and handlers.
pub mod entries;

// Shared internal adapters and test harnesses used across batches.
pub mod executor_adapters;
pub mod mcp_contract_server;
pub mod provider_cli;

// 82 server-backed catalog extension modules.
pub mod action_review;
pub mod activity_board;
pub mod advisor;
pub mod agent_annotations;
pub mod agent_browser;
pub mod agent_calendar;
pub mod agent_checklists;
pub mod agent_graph;
pub mod agent_session_inspector;
pub mod agent_terminals;
pub mod agent_traces;
pub mod agentation;
pub mod android_emulator;
pub mod animation;
pub mod automation_groups;
pub mod autoresearch;
pub mod branch_graph;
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
pub mod doc_review;
pub mod dream;
pub mod environment_modal_sandbox;
pub mod evolve;
pub mod external_taskboard;
pub mod forage;
pub mod git_worktrees;
pub mod github_actions;
pub mod github_agent;
pub mod gitlab_merge_requests;
pub mod graph_studio;
pub mod harness_ops;
pub mod im_bots;
pub mod interactive_answers;
pub mod ios_simulator;
pub mod jsonl_viewer;
pub mod linear;
pub mod machine_files;
pub mod machines_glance;
pub mod notion;
pub mod office_readonly;
pub mod open_design;
pub mod openspec_review;
pub mod parquet_viewer;
pub mod postgres_viewer;
pub mod project_memory;
pub mod promptsmith;
pub mod provider_antigravity;
pub mod provider_freehand;
pub mod provider_limits;
pub mod provider_pi;
pub mod ralph_loops;
pub mod read_aloud;
pub mod references;
pub mod russian_glossary;
pub mod scheduled_send;
pub mod session_collab;
pub mod session_environment;
pub mod session_handoff;
pub mod session_resume;
pub mod session_search;
pub mod shared_notes;
pub mod shared_worktree;
pub mod side_chat;
pub mod software_factory;
pub mod specialists;
pub mod sqlite_viewer;
pub mod subagent_claude_code;
pub mod subagent_codex;
pub mod tencent_docs;
pub mod voice_input;
pub mod work_cost;
pub mod work_progress;
pub mod workspace_editor;
pub mod workspaces;
pub mod xcode_builds;

pub use entries::{SERVER_ENTRIES, ServerEntry, find_server_entry};
