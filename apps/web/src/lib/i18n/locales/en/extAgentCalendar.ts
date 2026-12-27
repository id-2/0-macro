// English messages for `rox.agent-calendar` (namespace `extAgentCalendar`).
export default {
  card_name: 'Agent calendar',
  card_summary: 'Activity calendar and timesheet breakdown by day and project.',
  card_description:
    'Inspect how many hours and agent sessions ran across each day and project with empty-safe aggregates and bar charts.',
  help_overview:
    'Switch between By day and By project tabs to inspect agent session activity.',
  panel_calendar_title: 'Agent calendar',
  tool_timesheet_title: 'Get agent timesheet',
  perm_sessions_read_reason:
    'Aggregate session timestamps and project links into calendar totals.',
  tab_by_day: 'By day',
  tab_by_project: 'By project',
  aria_view_tabs: 'Timesheet grouping',
  chart_by_day_title: 'Hours by day',
  chart_by_project_title: 'Hours by project',
  series_hours: 'Hours',
  metric_total_hours: '{{hours}} h total',
  metric_total_sessions: '{{count}} sessions',
  row_breakdown: '{{hours}} h, {{sessions}} sessions',
  empty_title: 'No recorded activity',
  empty_body: 'Session totals appear once agent runs are recorded.',
  error_permission_denied:
    'Permission sessions.read is required to view activity.',
} as const;
