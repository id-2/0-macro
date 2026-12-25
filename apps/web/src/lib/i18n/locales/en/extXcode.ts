export default {
  card_name: 'Xcode Builds',
  card_summary:
    'Trigger Xcode builds and inspect xcresult diagnostics and test failures.',
  card_description:
    'Run Xcode build, test, analyze, and clean actions on an attached macOS roxd runner. Inspect structured xcresult error summaries, warning summaries, and test failures directly in the side panel and status bar. Fails closed with executor_unavailable when no macOS runner is attached.',
  help_overview:
    'Attach a macOS roxd runner with xcodebuild access to execute builds. You can still parse and inspect xcresult JSON payloads locally without a runner.',
  listing_first_run: 'Open Xcode Builds',
  panel_xcode: 'Xcode Builds',
  slot_xcode_status: 'Xcode build status',
  tool_build_title: 'Run Xcode build',
  tool_status_title: 'Check Xcode build status',
  tool_last_failure_title: 'Inspect last Xcode failure',
  perm_sessions_read_reason:
    'Associate build runs and diagnostics with the active agent session.',
  perm_projects_read_reason:
    'Display Xcode build status alongside the selected project.',
  perm_process_launch_reason:
    'Launch xcodebuild on an attached macOS roxd runner when explicitly enabled.',
  'setting_default-configuration_label': 'Default build configuration',
  'setting_default-configuration_help':
    'Configuration preselected when queuing a new Xcode build.',
  setting_config_debug: 'Debug',
  setting_config_release: 'Release',
  'setting_max-diagnostics_label': 'Maximum diagnostics shown',
  ui_runner_unavailable: 'No macOS runner attached',
  ui_runner_unavailable_detail:
    'Build execution fails closed with executor_unavailable until a macOS roxd runner is attached. Diagnostic parsing stays available.',
  ui_status_idle: 'Xcode idle',
  ui_status_queued: 'Queued',
  ui_status_running: 'Running',
  ui_status_succeeded: 'Succeeded',
  ui_status_failed: 'Failed',
  ui_status_unavailable: 'No runner',
  ui_scheme_label: 'Scheme',
  ui_scheme_placeholder: 'AppScheme',
  ui_action_label: 'Action',
  ui_action_build: 'Build',
  ui_action_test: 'Test',
  ui_action_analyze: 'Analyze',
  ui_action_clean: 'Clean',
  ui_configuration_label: 'Configuration',
  ui_destination_label: 'Destination',
  ui_destination_placeholder: 'platform=iOS Simulator,name=iPhone 16',
  ui_queue_build: 'Queue build',
  ui_xcresult_heading: 'xcresult diagnostics inspector',
  ui_xcresult_placeholder: 'Paste xcresult JSON summary to inspect diagnostics',
  ui_parse_xcresult: 'Parse xcresult JSON',
  ui_clear_diagnostics: 'Clear',
  ui_errors_count: 'Errors',
  ui_warnings_count: 'Warnings',
  ui_test_failures_count: 'Test failures',
  ui_no_diagnostics: 'No diagnostics parsed yet.',
  ui_test_failures_heading: 'Test failures',
  ui_diagnostics_heading: 'Diagnostics',
  ui_build_history_heading: 'Recent runs',
  ui_no_runs: 'No build runs recorded.',
  error_invalid_scheme:
    'Scheme name is required and cannot contain control characters or start with a dash.',
  error_invalid_destination:
    'Destination cannot contain control characters or start with a dash.',
  error_invalid_project_path:
    'Project path cannot contain traversal segments or NUL bytes.',
  error_invalid_xcresult: 'The provided xcresult payload is not valid JSON.',
  error_executor_unavailable:
    'No macOS roxd runner is attached (executor_unavailable).',
} as const;
