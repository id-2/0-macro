// Namespace `extComputerControl`: package `rox.computer-control` (D24).
export default {
  card_name: 'Computer control',
  card_summary:
    'Let an agent work in one window you choose on macOS or Windows.',
  card_description:
    'The agent can see and operate only the window you pick. Passwords, sign-in screens, permission prompts and every other window stay out of reach. Revoking access stops input at once.',
  tool_act_title: 'Operate selected window',
  adapter_desktop_title: 'Desktop window control adapter',
  panel_settings: 'Computer control',
  perm_computer_control_reason:
    'Observe and send clicks or typing only to the one window you pick.',
  perm_sessions_read_reason: 'Bind window leases to the active agent session.',
  perm_process_launch_reason:
    'Start the signed Rox desktop helper on macOS or Windows.',
  setting_system_input_label:
    'Allow requests to use the system mouse and keyboard',
  setting_lease_label: 'Access ends after (minutes)',
  setting_max_hold_label: 'Maximum mouse hold duration (ms)',
  setting_protected_apps_label:
    'Extra apps the agent can never touch (comma-separated)',
  setting_screenshot_edge_label: 'Maximum screenshot long edge (px)',
  picker_title: 'Choose a window for the agent',
  picker_empty: 'No window can be shared right now.',
  action_grant_window: 'Share selected window',
  action_revoke: 'Revoke access',
  action_stop: 'Stop computer control',
  status_ready: 'Ready for window selection',
  error_protected_surface: 'This window is protected and cannot be controlled.',
  error_window_not_selected:
    'The agent can work only in the window you selected.',
  error_secure_field_focused:
    'Input is paused while a password field is active.',
  error_lease_revoked: 'Access was revoked. Choose the window again.',
  error_lease_expired: 'Access expired. Choose the window again.',
  error_session_locked: 'The screen is locked. Computer control is paused.',
  error_helper_unavailable:
    'The helper is not running. Open the extension settings.',
  error_os_permission_missing:
    'Grant Accessibility and Screen Recording to the Rox helper in system settings.',
  error_unsupported_platform:
    'Computer control works on macOS and Windows desktop only.',
  deny_section_title: 'Always blocked (hard deny-list)',
  deny_badge_password_managers: 'Password managers',
  deny_badge_login_keychain: 'Login and Keychain',
  deny_badge_consent_prompts: 'Consent and approval dialogs',
  deny_badge_extra_blocked: 'Custom blocked: {{count}}',
  deny_excluded_count: 'Excluded from picker: {{count}}',
  allowlist_title: 'Scoped window allowlist',
  allowlist_help:
    'Restrict window sharing to specific app bundle IDs or process names. Hard-denied apps can never be added.',
  allowlist_placeholder: 'com.example.notes',
  allowlist_add: 'Add',
  allowlist_empty: 'No app allowlist entries yet. Pick one window per request.',
  allowlist_denied_error:
    'This app is on the immutable hard deny-list and cannot be allowlisted.',
  allowlist_remove: 'Remove',
  audit_title: 'Action audit log',
  audit_empty: 'No actions recorded yet.',
  preview_title: 'Window snapshot preview',
  preview_placeholder: 'No snapshot captured yet for the selected window.',
  preview_alt: 'Selected desktop window snapshot',
  badge_allowed: 'Allowed',
  badge_mode_real: 'Real runtime',
  badge_mode_simulated: 'Simulated',
  help_undo:
    'Input already delivered cannot be undone. Check the window before the next step.',
};
