// English messages for `rox.external-taskboard` (namespace `extExternalTaskboard`).
export default {
  card_name: 'External task board',
  card_summary:
    'GitHub, GitLab, Gitea, Linear and Jira issues of a project as a list and a kanban board.',
  card_description:
    'Bind one external tracker to a project and view its issues in list or kanban board layout with pagination, caching and sync state. Switching the connected account clears all old cached rows immediately. Read-only in v0.1.',
  help_overview:
    'This version reads external issues without modifying them. Switching accounts purges cached data of the previous account.',
  listing_first_run: 'Open external task board',
  panel_board: 'External tasks',
  panel_settings: 'External task board',
  action_link_source: 'Link external tracker',
  command_refresh: 'Refresh external task board',
  keyword_taskboard: 'taskboard',
  keyword_kanban: 'kanban',
  tool_list_title: 'List cached external tracker issues',
  adapter_source_title: 'External tracker HTTP adapter',
  perm_tasks_read_reason:
    'Read project task metadata to bind an external tracker.',
  perm_sessions_read_reason:
    'Provide cached external tasks to agent sessions in the project.',
  perm_connections_use_reason:
    'Read external issues using the user-selected tracker connection.',
  perm_network_connect_reason:
    'Call official APIs of granted tracker hosts (GitHub, GitLab, Gitea, Linear, Jira).',
  setting_source_label: 'Tracker',
  source_github: 'GitHub',
  source_gitlab: 'GitLab',
  source_gitea: 'Gitea',
  source_linear: 'Linear',
  source_jira: 'Jira',
  'setting_github-repo_label': 'GitHub repository (owner/repo)',
  'setting_gitlab-project_label': 'GitLab project (host/group/project)',
  'setting_gitea-repo_label': 'Gitea repository (host/owner/repo)',
  'setting_linear-team-key_label': 'Linear team key',
  'setting_jira-base-url_label': 'Jira site URL (https://<site>.atlassian.net)',
  'setting_jira-project-key_label': 'Jira project key',
  'setting_default-layout_label': 'Default layout',
  layout_list: 'List',
  layout_board: 'Kanban board',
  'setting_cache-ttl-minutes_label': 'Cache TTL (minutes)',
  'setting_max-pages-per-sync_label': 'Maximum pages per sync',
  category_backlog: 'Backlog',
  category_todo: 'To do',
  category_in_progress: 'In progress',
  category_in_review: 'In review',
  category_done: 'Done',
  status_idle: 'Idle',
  status_syncing: 'Syncing page {{page}}',
  status_ok: 'Synced ({{count}} issues, {{pages}} pages)',
  status_partial: 'Partially synced ({{count}} issues)',
  status_stale: 'Showing cached data (stale)',
  status_error: 'Sync failed',
  error_AUTH_REQUIRED: 'Connect the tracker account again.',
  error_HOST_NOT_GRANTED: 'Access to this host is not granted.',
  error_RATE_LIMITED: 'Tracker rate limit reached. Retry after {{seconds}} s.',
  error_PAGINATION_LOOP:
    'Tracker repeated a pagination cursor. Loading stopped.',
  error_JIRA_URL_INVALID: 'Jira URL must be an HTTPS atlassian.net address.',
  error_permission_denied:
    'The extension does not have permission to access tasks.',
  ui_empty: 'No cached external issues yet.',
} as const;
