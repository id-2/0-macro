// Namespace `extProviderFreehand`: package `rox.provider-freehand`.
export default {
  card_name: 'Freehand provider',
  card_summary: 'Freehand ACP diagnostics, controls, and stream status.',
  card_description:
    'Connects Rox agent sessions to the Freehand ACP provider CLI. Provides live ACP diagnostics, pause and cancel session controls, and bounded stream event inspection while failing closed without a paired runtime.',
  help_overview:
    'Verify Freehand ACP connectivity with Probe diagnostics. Stream events stay bounded by the configured buffer limit and never include raw stderr.',
  listing_task: 'Run tasks with Freehand ACP',
  listing_example:
    'Probe Freehand ACP diagnostics, pause or cancel an active run, and inspect buffered stream events.',
  listing_cap_diagnostics: 'ACP binary and protocol diagnostics',
  listing_cap_controls: 'Session pause, resume, and cancel controls',
  listing_cap_stream: 'Bounded stream status inspector',
  listing_first_run: 'Open Freehand panel',
  kw_freehand: 'freehand',
  kw_acp: 'acp',
  kw_provider: 'provider',
  slot_provider_icon_title: 'Freehand provider icon',
  panel_freehand: 'Freehand',
  adapter_freehand_title: 'Freehand ACP executor adapter',
  tool_run_title: 'Run Freehand prompt',
  perm_sessions_read_reason:
    'Read active session state, diagnostics, and stream status.',
  perm_process_launch_reason:
    'Launch the allowlisted Freehand CLI on the paired machine.',
  perm_agents_delegate_reason:
    'Delegate prompts from the current agent session to Freehand.',
  setting_executable_path_label: 'Freehand CLI path',
  setting_executable_path_help:
    'Must point to an allowlisted freehand executable.',
  setting_protocol_label: 'ACP protocol version',
  setting_protocol_help: 'Numeric Freehand ACP protocol version (e.g. 1).',
  setting_stream_limit_label: 'Stream buffer limit',
  setting_stream_limit_help:
    'Maximum stream events retained in the inspector (10-500).',
  status_connected: 'Connected',
  status_detached: 'Detached',
  status_degraded: 'Degraded',
  status_error: 'Error',
  tab_diagnostics: 'Diagnostics',
  tab_stream: 'Stream',
  action_probe: 'Probe ACP',
  action_pause: 'Pause',
  action_resume: 'Resume',
  action_cancel: 'Cancel',
  toast_control_updated: 'Freehand session control updated.',
  toast_cancel_requested: 'Cancellation requested for Freehand.',
  toast_probe_requested: 'Freehand ACP probe requested.',
  label_stream_buffer: 'Buffered events',
  value_stream_count: '{{count}} / {{limit}}',
  empty_stream: 'No Freehand stream events recorded yet.',
  empty_diagnostics: 'No ACP diagnostic checks recorded yet.',
  check_ok: 'OK',
  aria_provider_icon: 'Freehand provider badge',
  aria_panel: 'Freehand provider panel',
  aria_tabs: 'Freehand inspector tabs',
  diag_sessions_read_missing: 'Permission sessions.read is revoked.',
  diag_process_launch_missing: 'Permission process.launch is not granted.',
  diag_executable_invalid:
    'Executable path must target the allowlisted freehand CLI.',
  diag_protocol_invalid: 'ACP protocol version must be numeric (e.g. 1.0).',
};
