// Namespace `extAgentBrowser`: package `rox.agent-browser`.
export default {
  card_name: 'Agent Browser',
  card_summary:
    'Let an agent drive an isolated browser and show a live preview in the conversation.',
  card_description:
    'The agent opens an isolated browser on a runtime you choose, runs page actions, captures screenshots, and displays a live preview card. You can take over or revoke control at any time. Sessions close after 20 minutes of inactivity.',
  help_overview:
    'Ask the agent to open an allowed page. A live preview card appears in the conversation with Take over and Revoke control actions.',
  listing_first_run: 'Revoke all active browser sessions',
  tool_open_title: 'Open isolated browser',
  tool_read_title: 'Read a page',
  tool_run_title: 'Run browser action',
  tool_preview_title: 'Capture preview frame',
  tool_takeover_title: 'Ask you to take over',
  tool_close_title: 'Close browser session',
  action_revoke: 'Revoke control',
  action_take_over: 'Take over',
  command_revoke_all: 'Revoke all browser control',
  panel_settings: 'Agent Browser',
  adapter_browser_host: 'Isolated browser executor',
  perm_sessions_read_reason:
    'Bind each browser session to its owning agent session.',
  perm_computer_control_reason:
    'Start and drive an isolated browser on the selected runtime.',
  perm_process_launch_reason:
    'Launch the isolated Chromium process on the selected runtime.',
  perm_network_connect_reason: 'Open only the hosts you allow.',
  perm_files_write_reason:
    'Store temporary screenshots until the browser session closes.',
  setting_allowed_hosts_label: 'Allowed hosts',
  setting_allowed_hosts_help:
    'Comma-separated hostnames the browser may visit (for example 127.0.0.1, localhost).',
  setting_idle_timeout_label: 'Idle timeout (minutes)',
  setting_run_timeout_label: 'Action timeout (seconds)',
  setting_preview_enabled_label: 'Show live preview frames in chat',
  state_live: 'Live',
  state_ended: 'Ended',
  state_revoked: 'Revoked',
  state_unavailable: 'Unavailable',
  ui_frame_sequence: 'Frame #{{seq}}',
  ui_no_frame: 'Preview frame unavailable',
  ui_revoked_notice:
    'Control was revoked. No further browser actions will run.',
  ui_takeover_notice: 'You took over this browser session.',
  ui_agent_resumed_notice: 'Agent control resumed for this browser session.',
  ui_takeover_toggle: 'Human takeover',
  ui_refs_heading: 'Accessibility refs',
  ui_refs_empty: 'No interactive accessibility refs reported yet.',
  ui_navigate_placeholder: 'https://example.com or http://127.0.0.1:8080',
  ui_fill_placeholder: 'Value to enter for {{ref}}',
  ui_action_queued: 'Queued {{action}} request.',
  ui_active_sessions: 'Active browser sessions: {{count}}',
  ui_no_active_sessions: 'No active browser sessions.',
  ui_blocked_schemes_hint:
    'Only https:// and loopback http:// hosts in the allowlist are permitted. file://, chrome://, javascript:, data:, and cloud metadata hosts are always blocked.',
  slot_toolbar_title: 'Agent Browser controls',
  state_takeover: 'Takeover',
  action_navigate: 'Navigate',
  action_click_ref: 'Click',
  action_fill_ref: 'Fill',
  action_release_takeover: 'Release to agent',
  diag_missing_control: 'Browser control permission is not granted.',
  diag_missing_hosts: 'No allowed hosts are configured.',
  error_control_revoked: 'Control was revoked. Open a new session to continue.',
  error_host_not_allowed: 'This host is not in the allowed list.',
  error_browser_missing: 'No Chromium browser was found on this runtime.',
  error_session_not_owned:
    'This browser session belongs to another agent session.',
  error_action_blocked:
    'Action blocked while human takeover or revocation is active.',
  error_executor_unavailable: 'No browser executor backend is configured.',
};
