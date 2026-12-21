// English messages for `rox.activity-board` (namespace `extActivityBoard`).
export default {
  card_name: 'Activity board',
  card_summary:
    'Work in progress across projects, with executor state, completion and data freshness.',
  card_description:
    'See agent work across your projects on one board. Each card shows session status, runtime health, attention items and completion results. When the data source drops, cards visibly show when they were last confirmed without false success.',
  help_overview:
    'A stale card displays the last confirmed state before source loss. Reconnecting reconciles every session without duplicates.',
  listing_first_run: 'Open activity board',
  panel_board: 'Activity board',
  panel_session_board: 'Session activity',
  panel_settings: 'Activity board',
  action_dismiss_attention: 'Dismiss attention notice',
  command_open_board: 'Open activity board',
  keyword_board: 'board',
  keyword_status: 'status',
  tool_show_title: 'Show activity board snapshot',
  perm_sessions_read_reason:
    'Read the state and completion results of sessions you can view.',
  perm_tasks_read_reason:
    'Read linked tasks and project groupings for active sessions.',
  perm_profile_read_reason:
    'Read executor runtime health for sessions in your profile.',
  'setting_stale-after-seconds_label': 'Mark data stale after (seconds)',
  'setting_stale-after-seconds_help':
    'Seconds without source confirmation before cards show stale (15 to 900).',
  'setting_group-by_label': 'Group by',
  'setting_group-by_project': 'Project',
  'setting_group-by_executor': 'Executor',
  'setting_group-by_status': 'Status',
  'setting_recent-completed-limit_label': 'Recently completed cards',
  'setting_show-offline-executors_label': 'Show offline executors on cards',
  column_working: 'Working',
  column_attention: 'Needs attention',
  column_completed: 'Completed',
  column_failed: 'Failed',
  freshness_live: 'Live',
  freshness_stale: 'Stale since {{time}}',
  freshness_recovering: 'Updating',
  executor_connected: 'Connected',
  executor_offline: 'Offline',
  executor_reconnecting: 'Reconnecting',
  ui_empty: 'No active or recent agent sessions.',
  error_source_lost: 'Connection lost. Showing last confirmed state.',
  error_permission_denied:
    'The extension does not have permission to read sessions.',
} as const;
