export default {
  card_name: 'Android Emulator',
  card_summary:
    'Control Android Virtual Devices (AVDs) with strict refusal of physical devices.',
  card_description:
    'List and boot Android Virtual Devices, send back, home, and recent navigation commands, and inspect the ADB action log. Only emulator-* serials are permitted; physical USB and TCP device serials are strictly refused. Fails closed with executor_unavailable when no roxd runner is attached.',
  help_overview:
    'Choose an AVD name or enter an emulator-* serial (for example emulator-5554). Physical device serials are always rejected before any command runs.',
  listing_first_run: 'Open Android Emulator',
  panel_android_emulator: 'Android Emulator',
  tool_list_avds_title: 'List Android AVDs',
  tool_boot_title: 'Boot Android AVD',
  tool_screenshot_title: 'Capture Android Emulator screenshot',
  tool_action_title: 'Run Android Emulator action',
  perm_sessions_read_reason:
    'Associate emulator controls and ADB logs with the active agent session.',
  perm_process_launch_reason:
    'Run adb and emulator commands on an attached roxd runner when explicitly enabled.',
  'setting_allow-cold-boot_label': 'Allow cold boot option by default',
  'setting_max-log-entries_label': 'Maximum ADB log entries',
  ui_runner_unavailable: 'No emulator runner attached',
  ui_runner_unavailable_detail:
    'ADB and AVD execution fails closed with executor_unavailable until a roxd runner is attached. Physical device serials remain blocked.',
  ui_policy_badge: 'Emulators only',
  ui_avd_label: 'AVD profile',
  ui_serial_label: 'Emulator serial',
  ui_serial_placeholder: 'emulator-5554',
  ui_cold_boot_label: 'Cold boot on launch',
  ui_boot_avd: 'Boot AVD',
  ui_shutdown_emulator: 'Shutdown',
  ui_nav_heading: 'Navigation controls',
  ui_nav_back: 'Back',
  ui_nav_home: 'Home',
  ui_nav_recent: 'Recent',
  ui_action_screenshot: 'Screenshot',
  ui_validate_serial: 'Select serial',
  ui_active_serial: 'Active serial',
  ui_adb_log_heading: 'ADB action log',
  ui_adb_log_empty: 'No ADB actions recorded.',
  ui_log_refused: 'Refused',
  ui_log_unavailable: 'Unavailable',
  ui_log_recorded: 'Recorded',
  error_physical_device_refused:
    'Refused: only emulator-* serials are permitted. Physical USB and TCP devices are blocked.',
  error_invalid_avd_name:
    'Invalid AVD name. Use letters, digits, dots, underscores, or hyphens without traversal.',
  error_executor_unavailable:
    'No roxd emulator runner is attached (executor_unavailable).',
} as const;
