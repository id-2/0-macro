// Namespace `extSessionEnvironment`: package `rox.session-environment`.
export default {
  card_name: 'Session environment',
  card_summary:
    "Run a session's tool calls on an allowlisted SSH host in a chosen directory.",
  card_description:
    'Adds an SSH host and working directory selector to agent sessions. Host aliases must be explicitly allowlisted and their SSH keys pinned. On disconnect, tool calls fail cleanly and nothing ever falls back to local execution.',
  help_overview:
    'Add SSH host aliases and SHA256 fingerprints in settings. If the SSH link drops, the session stays pinned to that host and refuses execution until reconnected or cleared by you.',
  listing_first_run: 'Inspect session environment panel',
  adapter_ssh_env: 'SSH session environment executor',
  action_choose_env: 'Choose SSH environment',
  panel_environment: 'Session environment',
  panel_settings: 'SSH hosts',
  perm_sessions_read_reason:
    'Read the active agent session and its environment selection.',
  perm_sessions_write_reason:
    'Record the chosen SSH host and directory on the session.',
  perm_process_launch_reason:
    'Invoke the local OpenSSH client on the paired desktop machine.',
  perm_network_connect_reason:
    'Open an SSH connection to allowlisted hosts only.',
  perm_files_read_reason:
    'Read host aliases from your SSH configuration on request.',
  setting_hosts_label: 'Allowed SSH host aliases',
  setting_hosts_help:
    'Comma-separated SSH aliases permitted for selection. Empty means none.',
  setting_host_keys_label: 'Pinned SSH host keys',
  setting_host_keys_help: 'Semicolon-separated host=SHA256:... entries.',
  setting_connect_timeout_label: 'Connect timeout (ms)',
  label_local_machine: 'Local machine',
  ui_host: 'Host: {{host}}',
  ui_cwd: 'Directory: {{cwd}}',
  ui_status_connected: 'Connected',
  ui_status_disconnected: 'Disconnected (no local fallback)',
  ui_status_revoked: 'Lease revoked',
  error_unreachable: 'Cannot reach {{host}}. Nothing ran locally.',
  error_host_key:
    'The SSH key of {{host}} is unknown or changed. Verify the fingerprint first.',
  error_not_directory: '{{host}} has no such directory.',
  error_unknown_host: 'Host {{host}} is not in the allowlist.',
  diag_no_hosts: 'No SSH hosts are allowlisted yet.',
  diag_missing_ssh_perms:
    'SSH execution permissions (process.launch / network.connect) are not granted.',
  ui_selected_toast: 'Session environment updated',
};
