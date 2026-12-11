// Namespace `extRalphLoops`: package `rox.ralph-loops`.
export default {
  card_name: 'Ralph loops',
  card_summary: 'A new subagent for every iteration.',
  card_description:
    'Ask for a Ralph loop with a goal. Rox starts a fresh agent for each round with only the goal and the previous bounded report. The loop ends on completion, blocker, round limit, or early stop.',
  help_overview:
    'Completion is based on the worker report. Each round starts an isolated agent session and counts toward the global round budget.',
  listing_task: 'Run fresh-agent Ralph iterations',
  listing_example:
    'Run two explicit passes with distinct subagent sessions, global budget enforcement, and early stop.',
  listing_cap_fresh_agent: 'Fresh isolated subagent session on every round',
  listing_cap_budget: 'Global round ceiling and bounded handoff reports',
  listing_cap_stop:
    'Early stop halts the active round and prevents further passes',
  listing_first_run: 'Stop active Ralph loop',
  kw_ralph: 'ralph',
  kw_loop: 'loop',
  kw_iteration: 'iteration',
  kw_stop: 'stop',
  tool_ralph_title: 'Run Ralph loop',
  tool_ralph_report_title: 'Submit Ralph round report',
  command_stop_ralph: 'Stop Ralph loop',
  panel_settings: 'Ralph loops',
  perm_sessions_read_reason: 'Read calling session info and round reports.',
  perm_sessions_start_reason:
    'Start one fresh agent session per round up to the configured limit.',
  perm_sessions_write_reason:
    'Stop active round sessions started by this loop.',
  perm_agents_delegate_reason:
    'Delegate isolated iteration rounds from the current session.',
  'setting_max-rounds_label': 'Round limit',
  'setting_max-rounds_help':
    'Default round count and maximum ceiling any single request may ask for (1-256).',
  'setting_max-handoff-chars_label':
    'Maximum handoff report length (characters)',
  'setting_max-handoff-chars_help':
    'Largest structured report passed between consecutive rounds.',
  'setting_max-result-chars_label': 'Maximum final result length (characters)',
  'setting_max-result-chars_help':
    'Upper bound on the final serialized Ralph result.',
  'setting_agent-id_label': 'Round agent',
  'setting_agent-id_help': 'Leave empty to use the calling session agent.',
  ui_status_running: 'Running (round {{rounds}})',
  ui_status_complete: 'Completed (rounds: {{rounds}})',
  ui_status_blocked: 'Blocked (rounds: {{rounds}})',
  'ui_status_budget-limited': 'Round limit reached: {{rounds}}',
  ui_status_aborted: 'Stopped at round {{rounds}}',
  'ui_status_round-failed': 'Round {{rounds}} failed without a report',
  ui_agents_started: 'Fresh sessions started: {{count}}',
  ui_stop: 'Stop',
  ui_stop_requested: 'Stop requested for the active Ralph loop.',
  ui_no_active_run: 'No active Ralph loop to stop.',
  aria_ralph_card: 'Ralph loop run status',
  aria_stop_ralph: 'Stop this Ralph loop',
  aria_settings_page: 'Ralph loops settings',
  diag_sessions_read_missing: 'Permission sessions.read is revoked.',
  diag_sessions_start_missing: 'Permission sessions.start is revoked.',
  diag_sessions_write_missing: 'Permission sessions.write is revoked.',
  diag_max_rounds_invalid: 'Round limit must be an integer between 1 and 256.',
  error_round_failed: 'Round {{round}} ended without a report.',
  error_invalid_result:
    'A round returned a report that does not match the schema.',
  error_args_invalid:
    'Objective is empty or the round limit is outside 1..{{max}}.',
  error_aborted: 'The Ralph loop was stopped.',
};
