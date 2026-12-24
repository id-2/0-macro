// Namespace `extSubagentClaudeCode`: package `rox.subagent-claude-code`.
export default {
  card_name: 'Claude Code subagent',
  card_summary: 'Delegate one task to Claude Code.',
  card_description:
    'Hand one self-contained task to a fresh non-persisted Claude Code run in the session folder. Delegations share no history and stderr never enters the session.',
  help_overview:
    'Each task runs once in a new process with no session persistence. Tasks share no history. Files changed before a cancel are not restored.',
  listing_task: 'Delegate one task to Claude Code',
  listing_example:
    'Run two isolated Claude Code delegations with no shared history and no stderr leakage.',
  listing_cap_one_shot: 'Fresh non-persisted process per delegated task',
  listing_cap_no_history: 'Zero shared history and zero stderr leak',
  listing_cap_isolation:
    'Clear auth refusal; no Rox tokens or extra data access',
  listing_first_run: 'Cancel active Claude Code delegation',
  kw_claude: 'claude',
  kw_subagent: 'subagent',
  kw_delegate: 'delegate',
  kw_cancel: 'cancel',
  tool_subagent_claude_code_title: 'Claude Code subagent',
  adapter_claude_title: 'Claude Code headless CLI adapter',
  command_cancel_delegation: 'Cancel Claude Code delegation',
  panel_settings: 'Claude Code subagent',
  perm_sessions_read_reason:
    'Check access to the calling session and record delegation lineage.',
  perm_process_launch_reason:
    'Start the allowlisted Claude Code CLI on your machine for each delegated task.',
  perm_agents_delegate_reason:
    'Delegate one self-contained task from the current agent session.',
  'setting_executable-path_label': 'Path to the Claude Code CLI',
  'setting_executable-path_help':
    'Must point to an allowlisted claude binary on the session machine.',
  setting_model_label: 'Model',
  setting_model_help: 'Leave empty to use Claude Code native model settings.',
  'setting_permission-mode_label': 'Permission mode',
  'setting_permission-mode_help':
    'Non-interactive permission mode for Claude Code headless runs.',
  'setting_permission-mode_dont-ask': 'Deny anything not already allowed',
  'setting_permission-mode_accept-edits':
    'Accept file edits, deny other requests',
  'setting_permission-mode_auto': 'Let Claude Code classifier decide',
  'setting_permission-mode_plan': 'Plan only and return the plan',
  'setting_permission-mode_bypass':
    'Skip permission checks (needs machine permission bypass)',
  'setting_dispose-grace-ms_label': 'Shutdown grace period (ms)',
  'setting_dispose-grace-ms_help':
    'Time to wait before force-killing a cancelled Claude Code process (500-30000).',
  ui_status_running: 'Running',
  ui_status_completed: 'Completed',
  ui_status_error: 'Failed',
  ui_status_aborted: 'Cancelled',
  ui_cancel: 'Cancel',
  ui_cancel_requested:
    'Cancellation requested for the delegated Claude Code task.',
  ui_no_active_delegation: 'No active Claude Code delegation to cancel.',
  aria_delegation_card: 'Claude Code subagent delegation result',
  aria_cancel_delegation: 'Cancel this delegated Claude Code task',
  aria_settings_page: 'Claude Code subagent settings',
  diag_sessions_read_missing: 'Permission sessions.read is revoked.',
  diag_process_launch_missing:
    'Permission process.launch is not granted on this machine.',
  diag_executable_invalid:
    'Executable path must target the allowlisted claude CLI.',
  diag_grace_invalid: 'Shutdown grace period must be between 500 and 30000 ms.',
  error_executable_missing: 'Claude Code CLI was not found at {{path}}.',
  error_not_signed_in:
    'Claude Code is not signed in on this machine. Sign in, then retry.',
  error_failed:
    'Claude Code stopped before giving an answer ({{stage}}, {{category}}).',
  error_aborted: 'The delegated Claude Code task was cancelled.',
  error_executor_unavailable: 'This session has no connected machine.',
  slot_provider_icon_title: 'Claude Code provider badge',
  ui_stream_heading: 'Live stream log',
  ui_stream_empty: 'No stream events recorded yet.',
  ui_stream_show: 'Stream',
  ui_stream_hide: 'Hide stream',
  ui_pause: 'Pause',
  ui_resume: 'Resume',
  ui_paused_badge: 'Paused',
  ui_pause_requested: 'Pause state updated for this Claude Code task.',
  ui_approval_heading: 'Pending approval request',
  ui_approve: 'Approve',
  ui_deny: 'Deny',
  ui_approval_approved: 'Approved',
  ui_approval_denied: 'Denied',
  ui_approval_recorded: 'Approval decision recorded.',
  ui_tab_output: 'Result',
  ui_tab_stream: 'Stream',
  ui_settings_saved: 'Claude Code subagent settings saved.',
  aria_provider_icon: 'Claude Code provider icon',
  aria_stream_log: 'Claude Code stream log',
  aria_approval_card: 'Claude Code approval request card',
};
