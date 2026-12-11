// Namespace `extAgentSessionInspector`: package `rox.agent-session-inspector` (D13).
export default {
  card_name: 'Inspector',
  card_summary:
    'Session statistics and diagnostics with strict secret redaction.',
  card_description:
    'Shows what Rox recorded for an agent session: events grouped by turn and step, failure location by event, and per-turn statistics for tokens, cache, latency, model time and tool time. Secrets are hidden in the UI and export. Foreign sessions remain inaccessible.',
  help_overview:
    'Open Inspector beside any agent session you can access. Switch between Events and Statistics, filter by event type to pinpoint failures, or export redacted diagnostics JSON.',
  listing_task:
    'Diagnose failures and inspect per-turn token and latency statistics for an agent session.',
  listing_example:
    'Filter a 3-turn session by "tool" to locate a failed call and inspect its turn and step ancestry.',
  listing_first_run: 'Open Inspector',
  cap_events_log:
    'Events grouped by turn and step with type filter and failure locator',
  cap_statistics:
    'Per-turn statistics: tokens, cache hit ratio, first-token latency, model and tool time',
  cap_redacted_export:
    'Defense-in-depth secret redaction in UI and JSON diagnostics export',
  keyword_inspector: 'inspector',
  keyword_diagnostics: 'diagnostics',
  keyword_statistics: 'statistics',
  panel_inspector: 'Inspector',
  panel_settings: 'Inspector',
  action_open_inspector: 'Open in Inspector',
  action_export: 'Export diagnostics',
  action_locate_failure: 'Locate failure',
  command_export_diagnostics: 'Export session diagnostics',
  tool_inspect_session_title: 'Inspect session diagnostics',
  perm_sessions_read_reason:
    'Show redacted events and statistics for sessions you can already open.',
  'setting_default-view_label': 'Default tab',
  'setting_default-view_help':
    'Choose whether Inspector opens on Events or Statistics.',
  'setting_extra-redaction-patterns_label': 'Extra redaction patterns',
  'setting_extra-redaction-patterns_help':
    'Additive regex patterns applied on top of host redaction rules; cannot disable built-in rules.',
  view_events: 'Events',
  view_statistics: 'Statistics',
  filter_type: 'Filter by type',
  filter_failures_only: 'Failures only',
  status_ok: 'OK',
  status_running: 'Running',
  status_failed: 'Failed',
  status_cancelled: 'Cancelled',
  ui_turn_step: 'Turn {{turn}} · Step {{step}}',
  ui_ancestry: 'Turn {{turn}} / Step {{step}}',
  ui_open_session_first:
    'Open an agent session to inspect its events and statistics.',
  ui_no_events: 'No matching events recorded for this session.',
  col_turn: 'Turn',
  col_steps: 'Steps',
  col_tokens: 'Tokens',
  col_cache: 'Cache',
  col_first_token: 'First token',
  col_model_ms: 'Model',
  col_tool_ms: 'Tools',
  col_errors: 'Errors',
  toast_export_ready:
    'Open Inspector on a session to download redacted diagnostics JSON.',
  redacted: '[hidden]',
  help_redaction:
    'Secrets, headers, raw tool arguments and metadata are hidden in the view and in exports.',
  error_no_access: 'You do not have access to this session.',
  error_no_permission: 'Inspector needs permission to read agent sessions.',
  aria_inspector_region: 'Session inspector panel',
  aria_settings_region: 'Session inspector settings',
  aria_view_tabs: 'Inspector views',
  aria_tab_events: 'Show session events',
  aria_tab_statistics: 'Show session statistics',
  aria_locate_failure: 'Jump to first failed event',
  aria_export_diagnostics: 'Export redacted diagnostics JSON',
  aria_failures_only: 'Show failed events only',
  aria_select_event: 'Select event {{type}} at turn {{turn}} step {{step}}',
  aria_event_detail: 'Selected event details and ancestry',
  aria_stats_table: 'Per-turn session statistics',
};
