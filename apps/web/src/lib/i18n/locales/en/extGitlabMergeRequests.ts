export default {
  card_name: 'GitLab panel',
  card_summary: 'Merge request changes and checks beside the session.',
  card_description:
    'Keep a GitLab merge request beside your conversation. See its state, pipeline jobs and the diff at the current head. Start a session in a separate worktree to isolate a task.',
  help_readonly:
    'Version 1 is read-only. Comment, approve and merge in GitLab.',
  listing_first_run: 'Open GitLab merge request panel',
  panel_gitlab_mr: 'GitLab merge request',
  panel_settings: 'GitLab panel settings',
  action_open_mr: 'Open merge request',
  action_start_worktree: 'Start session in worktree',
  action_connect_gitlab: 'Connect GitLab',
  perm_sessions_read_reason:
    "Finds merge request links in this session's tool results.",
  perm_network_connect_reason:
    'Reads merge requests, diffs and pipeline jobs from the GitLab hosts you list.',
  perm_secrets_use_reason:
    'Uses an opaque credential reference for GitLab sign-in. The token is stored encrypted and never exposed.',
  setting_hosts_label: 'GitLab hosts',
  setting_hosts_help:
    'Add a self-managed host by name, for example gitlab.example.com.',
  'setting_timeout-ms_label': 'Request timeout (ms)',
  'setting_max-output-bytes_label': 'Maximum response size (bytes)',
  'setting_status-batch-size_label': 'Status query batch size',
  'setting_max-concurrent-requests_label': 'Maximum concurrent requests',
  label_ci_checks: 'CI checks',
  label_changed_files: 'Changed files',
  state_no_mr_linked: 'No GitLab merge request linked to this session yet.',
  error_unauthenticated:
    'GitLab rejected the sign-in for {{host}}. Connect GitLab again.',
  error_unavailable: 'GitLab at {{host}} did not answer.',
  error_worktree_unavailable:
    'Worktree provider is unavailable. Enable Git worktrees or try again.',
  error_not_found:
    'This merge request does not exist or your account cannot see it.',
  error_stale: 'The merge request changed. Refresh to load the new head.',
  error_too_large: 'This diff is too large to show here. Open it in GitLab.',
  error_host_not_configured:
    '{{host}} is not in the list of GitLab hosts. Add it in the extension settings.',
  error_host_conflict: '{{host}} is already served by the GitHub integration.',
} as const;
