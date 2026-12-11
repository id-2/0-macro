// Namespace `extLinear`: package `rox.ext.linear`.
export default {
  card_name: 'Linear',
  card_summary: 'Find Linear issues by key and open them as cards.',
  card_description:
    "Uses your Linear account through Linear's official MCP server. Ask for an issue by its key and get a card with its title, state, and assignee. Read-only in this version.",
  help_overview:
    'Disabling the extension keeps your Linear connection. Disconnect it in Settings -> Integrations.',
  listing_first_run: 'Open a Linear issue',
  tool_find_issue_title: 'Find Linear issue by key',
  page_settings_title: 'Linear',
  action_open_issue: 'Open Linear issue',
  action_open_in_linear: 'Open in Linear',
  perm_connections_use_reason:
    'Call Linear through the official MCP connection you authorised.',
  perm_sessions_read_reason:
    'Drop cached issue state when a session closes or refreshes.',
  perm_network_connect_reason:
    "Reach Linear's hosted MCP endpoint at mcp.linear.app.",
  setting_issue_card_fields_label: 'Fields on the issue card',
  setting_issue_card_fields_help:
    'Comma-separated list of fields to show: state, assignee, priority, labels.',
  field_state: 'State',
  field_assignee: 'Assignee',
  field_priority: 'Priority',
  status_connected: 'Connected',
  error_not_connected:
    'Linear is not connected. Connect it in Settings -> Integrations.',
  error_consent_revoked: 'Access to Linear was revoked for this extension.',
  error_issue_not_found: 'No issue with this key is visible to your account.',
  error_invalid_key: 'Enter a key such as ENG-123.',
  error_admin_approval_required:
    'Your Linear workspace requires admin approval for this app.',
  error_upstream_unavailable: 'Linear MCP server is currently unavailable.',
};
