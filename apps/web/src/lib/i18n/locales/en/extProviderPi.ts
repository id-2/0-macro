// Namespace `extProviderPi`: package `rox.provider-pi`.
export default {
  card_name: 'Pi provider',
  card_summary: 'Pi ACP message editing and compaction inspector.',
  card_description:
    'Connects Rox agent sessions to the Pi ACP provider CLI. Inspects message-edit revisions, compaction strategies, and token savings while failing closed when no runtime executor is attached.',
  help_overview:
    'Toggle message editing and pick a compaction strategy for Pi sessions. Runtime controls apply on the paired machine.',
  listing_task: 'Run tasks with Pi ACP',
  listing_example:
    'Inspect Pi message-edit revisions, switch compaction strategy, and run on-demand compaction.',
  listing_cap_editing: 'Message-edit revision history',
  listing_cap_compaction: 'Compaction strategy and savings meter',
  listing_cap_controls: 'Session pause, resume, and cancel controls',
  listing_first_run: 'Open Pi panel',
  kw_pi: 'pi',
  kw_acp: 'acp',
  kw_provider: 'provider',
  slot_provider_icon_title: 'Pi provider icon',
  panel_pi: 'Pi',
  adapter_pi_title: 'Pi ACP executor adapter',
  tool_run_title: 'Run Pi prompt',
  perm_sessions_read_reason:
    'Read active session state, message-edit revisions, and compaction stats.',
  perm_process_launch_reason:
    'Launch the allowlisted Pi CLI on the paired machine.',
  perm_agents_delegate_reason:
    'Delegate prompts from the current agent session to Pi.',
  setting_executable_path_label: 'Pi CLI path',
  setting_executable_path_help: 'Must point to an allowlisted pi executable.',
  setting_compaction_strategy_label: 'Compaction strategy',
  setting_compaction_strategy_help:
    'Controls how Pi compacts older conversation turns.',
  strategy_auto: 'Automatic',
  strategy_manual: 'Manual only',
  strategy_preserve_recent: 'Preserve recent turns',
  setting_allow_edits_label: 'Allow message editing',
  setting_allow_edits_help:
    'Expose in-place message edit metadata for Pi ACP sessions.',
  status_connected: 'Connected',
  status_detached: 'Detached',
  tab_edits: 'Edits',
  tab_compaction: 'Compaction',
  action_compact: 'Compact now',
  action_pause: 'Pause',
  action_resume: 'Resume',
  action_cancel: 'Cancel',
  toast_compact_requested: 'Pi compaction requested.',
  toast_control_updated: 'Pi session control updated.',
  toast_cancel_requested: 'Cancellation requested for Pi.',
  label_compaction_savings: 'Compaction savings',
  value_tokens_transition: '{{before}} -> {{after}} tokens',
  value_saved_pct: '{{percent}}% saved',
  value_none: 'None',
  value_revision: 'rev {{rev}}',
  empty_edits: 'No message edits recorded yet.',
  aria_provider_icon: 'Pi provider badge',
  aria_panel: 'Pi provider panel',
  aria_tabs: 'Pi inspector tabs',
  diag_sessions_read_missing: 'Permission sessions.read is revoked.',
  diag_process_launch_missing: 'Permission process.launch is not granted.',
  diag_executable_invalid:
    'Executable path must target the allowlisted pi CLI.',
  diag_strategy_invalid:
    'Compaction strategy must be auto, manual, or preserve-recent.',
};
