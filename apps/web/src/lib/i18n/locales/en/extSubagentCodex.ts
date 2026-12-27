// Namespace `extSubagentCodex`: package `rox.subagent-codex`.
export default {
  card_name: 'Codex subagent',
  card_summary: 'Delegate one task to Codex through its app-server.',
  card_description:
    'Hand one self-contained task to a fresh Codex run in the session folder. The session gets back only the final answer or a short failure note. Codex uses its own sign-in and settings.',
  help_overview:
    'Each task runs once in an ephemeral Codex thread. There is no follow-up and no resume. Cancelling stops only the delegated task.',
  listing_task: 'Delegate one task to Codex',
  listing_example:
    'Run a focused task in an ephemeral Codex thread and return only the final answer.',
  listing_cap_one_shot: 'One-shot ephemeral app-server thread per task',
  listing_cap_cancel: 'Cancel stops only the delegated run',
  listing_cap_isolation: 'No Rox tokens or extra data access passed to child',
  listing_first_run: 'Cancel active Codex delegation',
  kw_codex: 'codex',
  kw_subagent: 'subagent',
  kw_delegate: 'delegate',
  kw_cancel: 'cancel',
  tool_subagent_codex_title: 'Codex subagent',
  adapter_codex_title: 'Codex CLI app-server adapter',
  command_cancel_delegation: 'Cancel Codex delegation',
  panel_settings: 'Codex subagent',
  perm_sessions_read_reason:
    'Check access to the calling session and record delegation lineage.',
  perm_process_launch_reason:
    'Start the allowlisted Codex CLI on your machine for each delegated task.',
  perm_agents_delegate_reason:
    'Delegate one self-contained task from the current agent session.',
  'setting_executable-path_label': 'Path to the Codex CLI',
  'setting_executable-path_help':
    'Must point to an allowlisted codex binary on the session machine.',
  setting_model_label: 'Model',
  setting_model_help: 'Leave empty to use Codex native model settings.',
  'setting_permission-mode_label': 'Approval mode',
  'setting_permission-mode_help':
    'Non-interactive approval policy passed to Codex thread/start.',
  'setting_permission-mode_never':
    'Never ask (blocked actions fail inside Codex)',
  'setting_permission-mode_approve': 'Let Codex review its own requests',
  'setting_permission-mode_bypass':
    'Skip approvals and sandbox (needs machine permission bypass)',
  'setting_dispose-grace-ms_label': 'Shutdown grace period (ms)',
  'setting_dispose-grace-ms_help':
    'Time to wait before force-killing a cancelled Codex process (500-30000).',
  ui_status_running: 'Running',
  ui_status_completed: 'Completed',
  ui_status_error: 'Failed',
  ui_status_aborted: 'Cancelled',
  ui_cancel: 'Cancel',
  ui_cancel_requested: 'Cancellation requested for the delegated Codex task.',
  ui_no_active_delegation: 'No active Codex delegation to cancel.',
  aria_delegation_card: 'Codex subagent delegation result',
  aria_cancel_delegation: 'Cancel this delegated Codex task',
  aria_settings_page: 'Codex subagent settings',
  diag_sessions_read_missing: 'Permission sessions.read is revoked.',
  diag_process_launch_missing:
    'Permission process.launch is not granted on this machine.',
  diag_executable_invalid:
    'Executable path must target the allowlisted codex CLI.',
  diag_grace_invalid: 'Shutdown grace period must be between 500 and 30000 ms.',
  error_executable_missing: 'Codex CLI was not found at {{path}}.',
  error_not_signed_in:
    'Codex is not signed in on this machine. Run codex login and retry.',
  error_failed:
    'Codex stopped before giving an answer ({{stage}}, {{category}}).',
  error_aborted: 'The delegated Codex task was cancelled.',
  error_executor_unavailable: 'This session has no connected machine.',
  slot_provider_icon_title: 'Codex provider badge',
  ui_stream_heading: 'App-server stream log',
  ui_stream_empty: 'No stream events recorded yet.',
  ui_pause: 'Pause',
  ui_resume: 'Resume',
  ui_paused_badge: 'Paused',
  ui_pause_requested: 'Pause state updated for this Codex task.',
  ui_approval_heading: 'Pending approval request',
  ui_approve: 'Approve',
  ui_deny: 'Deny',
  ui_approval_approved: 'Approved',
  ui_approval_denied: 'Denied',
  ui_approval_recorded: 'Approval decision recorded.',
  ui_tab_output: 'Result',
  ui_tab_stream: 'Stream',
  ui_settings_saved: 'Codex subagent settings saved.',
  aria_provider_icon: 'Codex provider icon',
  aria_stream_log: 'Codex app-server stream log',
  aria_approval_card: 'Codex approval request card',
};
