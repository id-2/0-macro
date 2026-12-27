// English messages for `rox.thread-status-badges` (namespace `extThreadStatusBadges`).
export default {
  card_name: 'Thread status badges',
  card_summary:
    'Show needs-you, blocked, waiting-dep, running, and done badges on sessions.',
  card_description:
    'Render compact status badges in sidebar session rows and thread headers with per-status visibility toggles in settings.',
  help_overview:
    'Toggle individual status badges in settings to highlight only the thread states you track.',
  slot_row_status_title: 'Session row status badge',
  slot_header_status_title: 'Thread header status badge',
  panel_settings_title: 'Thread status badges',
  perm_sessions_read_reason:
    'Read session status to render row and header badges.',
  'setting_show-needs-you_label': 'Show needs-you badge',
  'setting_show-blocked_label': 'Show blocked badge',
  'setting_show-waiting-dep_label': 'Show waiting-dep badge',
  'setting_show-running_label': 'Show running badge',
  'setting_show-done_label': 'Show done badge',
  status_needs_you: 'Needs you',
  status_blocked: 'Blocked',
  status_waiting_dep: 'Waiting dep',
  status_running: 'Running',
  status_done: 'Done',
  error_permission_denied:
    'Permission sessions.read is required for status badges.',
} as const;
