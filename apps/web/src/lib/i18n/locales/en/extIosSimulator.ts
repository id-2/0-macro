export default {
  card_name: 'iOS Simulator',
  card_summary:
    'Inspect iOS Simulator devices, appearance, rotation, and human takeover controls.',
  card_description:
    'Manage attached iOS Simulator devices by validated UUID UDID. Switch appearance and rotation, enforce human takeover locks that block agent actions, and review an audit log of UI commands. Fails closed with executor_unavailable when no macOS roxd runner is attached.',
  help_overview:
    'Select a simulator UDID to prepare controls. Turn on human takeover lock to block agent UI actions while you interact directly.',
  listing_first_run: 'Open iOS Simulator',
  panel_ios_simulator: 'iOS Simulator',
  tool_list_devices_title: 'List iOS Simulators',
  tool_attach_title: 'Attach to iOS Simulator',
  tool_screenshot_title: 'Capture iOS Simulator screenshot',
  tool_action_title: 'Run iOS Simulator action',
  perm_sessions_read_reason:
    'Associate simulator locks and action logs with the active agent session.',
  perm_process_launch_reason:
    'Invoke xcrun simctl on an attached macOS roxd runner when explicitly enabled.',
  'setting_default-appearance_label': 'Default simulator appearance',
  setting_appearance_light: 'Light',
  setting_appearance_dark: 'Dark',
  'setting_human-takeover-default_label':
    'Enable human takeover lock by default',
  ui_runner_unavailable: 'No macOS runner attached',
  ui_runner_unavailable_detail:
    'Simulator commands fail closed with executor_unavailable until a macOS roxd runner is attached.',
  ui_device_picker_label: 'Simulator device',
  ui_udid_label: 'Simulator UDID',
  ui_udid_placeholder: '00000000-0000-0000-0000-000000000000',
  ui_validate_udid: 'Attach UDID',
  ui_attached_badge: 'Attached',
  ui_detached_badge: 'No device attached',
  ui_appearance_label: 'Appearance',
  ui_rotation_label: 'Orientation',
  ui_orientation_portrait: 'Portrait',
  ui_orientation_landscape_left: 'Landscape left',
  ui_orientation_landscape_right: 'Landscape right',
  ui_orientation_upside_down: 'Upside down',
  ui_takeover_label: 'Human takeover lock (block agent actions)',
  ui_takeover_active: 'Takeover locked',
  ui_agent_allowed: 'Agent permitted',
  ui_quick_actions: 'Simulator controls',
  ui_action_tap: 'Tap center',
  ui_action_home: 'Home button',
  ui_action_screenshot: 'Screenshot',
  ui_action_rotate: 'Apply orientation',
  ui_action_appearance: 'Apply appearance',
  ui_audit_log_heading: 'UI action audit log',
  ui_audit_log_empty: 'No simulator actions recorded.',
  ui_audit_recorded: 'Recorded',
  ui_audit_refused: 'Refused',
  ui_audit_unavailable: 'Unavailable',
  error_invalid_udid:
    'Enter a valid canonical UUID UDID (8-4-4-4-12 hexadecimal characters).',
  error_human_takeover_active:
    'Agent actions are blocked while human takeover lock is enabled.',
  error_executor_unavailable:
    'No macOS roxd runner is attached (executor_unavailable).',
} as const;
