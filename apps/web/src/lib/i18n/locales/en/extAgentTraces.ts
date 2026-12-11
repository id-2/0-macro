// Namespace `extAgentTraces`: package `rox.agent-traces`.
export default {
  card_name: 'Agent traces',
  card_summary:
    'Timeline of tool calls, waits, errors and subagents with secret scrubbing.',
  card_description:
    'See where an agent spends time on every turn: tool calls, waits on you, errors and subagents. Filter spans, pinpoint the longest overlapping call, compare turns and export redacted OTLP JSON or HTML.',
  help_overview:
    'Open the Trace panel on any visible agent session to inspect phase totals, find the slowest overlapping call and export scrubbed timelines.',
  listing_task:
    'Inspect where an agent turn spent time across tools, waits, errors and subagents.',
  listing_example:
    'Find the slowest of three overlapping tool calls and export a redacted trace snapshot.',
  listing_first_run: 'Open Agent traces',
  cap_waterfall: 'Turn waterfall with phase breakdown and interval union',
  cap_slowest_call: 'Automatic highlight of the longest overlapping call',
  cap_redacted_export: 'Secret scrubbing in UI, OTLP JSON and HTML exports',
  keyword_traces: 'traces',
  keyword_waterfall: 'waterfall',
  keyword_otlp: 'otlp',
  panel_trace: 'Trace',
  panel_overview: 'Traces',
  panel_settings: 'Agent traces',
  action_trace_session: 'Trace this session',
  action_export_otlp: 'Export OTLP JSON',
  action_export_html: 'Export HTML snapshot',
  command_open_traces: 'Open Agent traces',
  tool_agent_traces_title: 'Inspect agent traces',
  perm_sessions_read_reason:
    'Read the redacted log projection of sessions you can open to build the timeline.',
  perm_network_connect_reason:
    'Optional: send redacted OTLP traces to a collector host you configure.',
  'setting_redaction-patterns_label': 'Extra redaction patterns',
  'setting_redaction-patterns_help':
    'Comma or newline-separated regex patterns added on top of built-in secret rules.',
  'setting_export-includes-arguments_label':
    'Include redacted arguments in exports',
  'setting_export-includes-arguments_help':
    'Off by default. Even when on, all detected secrets are replaced with [redacted].',
  'setting_otlp-endpoint_label': 'OTLP/HTTP traces endpoint',
  'setting_otlp-endpoint_help':
    'Optional collector URL for automatic turn export.',
  'setting_auto-export_label': 'Auto-export finished turns',
  'setting_auto-export_help':
    'Off by default. Requires optional network.connect permission.',
  phase_waiting: 'Waiting on you',
  phase_startup: 'Starting',
  phase_compaction: 'Compaction',
  phase_tools: 'Tools',
  phase_subagents: 'Subagents',
  phase_writing: 'Writing',
  phase_thinking: 'Thinking',
  phase_model: 'Model',
  filter_all: 'All',
  filter_tools: 'Tools',
  filter_subagents: 'Subagents',
  filter_waits: 'Waits',
  filter_errors: 'Errors',
  label_slowest: 'Slowest call',
  ui_turn_label: 'Turn #{{index}}',
  ui_compare_none: 'No comparison',
  ui_compare_heading: 'Turn comparison',
  ui_filter_placeholder: 'Filter spans...',
  ui_open_session_first: 'Open an agent session to inspect its trace.',
  ui_no_turns: 'No recorded turns for this session yet.',
  ui_timing_unavailable:
    'Replayed history detected: per-span timing may be approximate.',
  help_redaction:
    'UI views and exports replace keys, tokens and passwords with [redacted].',
  error_no_permission: 'Agent traces needs permission to read agent sessions.',
  error_no_turn: 'This session has no such turn.',
  error_export_blocked:
    'Auto-export needs the optional network.connect permission.',
  error_collector_failed: 'The OTLP collector did not accept the trace.',
  aria_traces_region: 'Agent traces panel',
  aria_overview_region: 'Agent traces overview',
  aria_settings_region: 'Agent traces settings',
  aria_select_turn: 'Select turn',
  aria_compare_turn: 'Select turn to compare',
  aria_filter_query: 'Filter spans by text',
  aria_filter_kind: 'Filter spans by category',
  aria_export_otlp: 'Export redacted OTLP JSON',
  aria_export_html: 'Export redacted HTML snapshot',
};
