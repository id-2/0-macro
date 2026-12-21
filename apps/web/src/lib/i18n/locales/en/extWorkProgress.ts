// Namespace `extWorkProgress`: package `rox.work-progress`.
export default {
  card_name: 'Work progress',
  card_summary: 'Task tree and timed reports for agent work.',
  card_description:
    'Shows what an agent is working on and what it finished. The task tree and progress bar follow the session. Timed reports record what changed in each period.',
  help_overview:
    'The agent publishes its task tree with a tool and marks tasks done as it works. The session plan of a coding agent appears in the same tree. Reports are off until you turn on the Reports part.',
  listing_first_run: 'Open the progress panel',
  part_reports: 'Timed reports',
  panel_progress: 'Progress',
  panel_settings: 'Work progress',
  command_open_panel: 'Open work progress',
  tool_progress_plan_title: 'Publish task tree',
  tool_progress_update_title: 'Update task status',
  tool_progress_read_title: 'Read task tree',
  perm_sessions_read_reason:
    'Check that you can open the session and read its plan.',
  perm_model_call_reason:
    "Write a short report per period with the session's model. Billed to the session owner. Used only when Timed reports is on.",
  'setting_report-intervals_label': 'Report intervals (minutes)',
  'setting_report-intervals_help':
    'One to five values, ascending, from 15 to 10080.',
  'setting_max-tasks_label': 'Tasks per session',
  'setting_max-tasks_help':
    'Upper bound on tasks in one session tree, 1 to 1000.',
  'setting_auto-open_label': 'Open the panel when a session gets a task tree',
  ui_empty: 'No task tree for this session yet',
  ui_progress: '{{done}} of {{total}} done',
  ui_percent: '{{percent}}%',
  ui_reports: 'Reports',
  ui_no_reports: 'No reports yet',
  ui_report_period: '{{level}}: {{start}} to {{end}}',
  ui_status_pending: 'Pending',
  ui_status_active: 'In progress',
  ui_status_done: 'Done',
  ui_status_blocked: 'Blocked',
  ui_status_retired: 'Retired',
  ui_intervals_invalid: 'Use one to five ascending values from 15 to 10080',
  ui_save: 'Save',
  ui_saved: 'Saved',
  ui_open_session_first: 'Open an agent session to see its progress',
  error_not_found: 'Session not found or not available to you',
  error_permission_denied: 'The extension lacks a permission for this',
};
