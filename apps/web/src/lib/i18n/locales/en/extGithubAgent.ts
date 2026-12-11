// English messages for `rox.github-agent` (namespace `extGithubAgent`).
export default {
  card_name: 'GitHub for Agents',
  card_summary:
    'Connect allowed repositories, pick an issue or pull request and hand its context to an agent.',
  card_description:
    'Shows issues and pull requests from the repositories you allow. Pick one in the composer or attach a selected diff fragment to an agent session. Revoking a repository clears it from search and cache immediately.',
  help_overview:
    'Allow at least one repository in settings. Cached issues and pull requests sync every 15 minutes and stay scoped to the allowed list.',
  listing_first_run: 'Open GitHub items',
  panel_items: 'GitHub',
  panel_settings: 'GitHub for Agents',
  action_attach_selection: 'Attach diff fragment',
  command_pick_item: 'Pick GitHub issue or pull request',
  keyword_github: 'github',
  keyword_pr: 'pull request',
  tool_list_items_title: 'List GitHub issues and pull requests',
  tool_get_item_title: 'Open GitHub issue or pull request',
  tool_send_diff_title: 'Send diff fragment to agent',
  perm_sessions_read_reason:
    'Read the active agent session to link issues and pull requests.',
  perm_sessions_start_reason:
    'Start an agent run with the selected issue, pull request or diff fragment.',
  perm_connections_use_reason:
    'Read issues and pull requests through your linked GitHub account.',
  perm_network_connect_reason: 'Call the GitHub REST API at api.github.com.',
  'setting_allowed-repos_label': 'Allowed repositories',
  'setting_allowed-repos_help':
    'Explicit list of owner/repo entries. Empty list syncs nothing.',
  'setting_sync-issues_label': 'Sync issues',
  'setting_sync-pull-requests_label': 'Sync pull requests',
  'setting_max-diff-lines_label': 'Maximum diff fragment lines',
  'setting_max-diff-lines_help':
    'Maximum lines included in one attached diff fragment (20 to 500).',
  ui_empty_allowlist:
    'No repositories are allowed yet. Add a repository in settings.',
  ui_empty_items:
    'No cached issues or pull requests for the allowed repositories.',
  ui_revoke_repo: 'Revoke repository',
  ui_send_to_agent: 'Send to agent',
  ui_refresh: 'Refresh',
  ui_diff_attached:
    'Attached {{file}}:{{start}}-{{end}} from {{repo}}#{{number}}',
  error_github_not_linked: 'Connect your GitHub account in Settings first.',
  error_repository_not_allowed: 'This repository is not in the allowed list.',
  error_rate_limited: 'GitHub rate limit reached. Sync resumes automatically.',
  error_permission_denied:
    'The extension does not have permission for this action.',
  diag_no_repos_allowed:
    'No repositories are allowed. Add at least one owner/repo entry.',
  diag_connection_missing:
    'GitHub connection or network access is not granted.',
} as const;
