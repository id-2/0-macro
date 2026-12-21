// Namespace `extConnectionsManager`: package `rox.connections.manager`.
export default {
  card_name: 'Connections',
  card_summary: 'Manage connectors and external MCP servers.',
  card_description:
    'One page for your connected apps and custom MCP servers. Add a server, test it, switch it on or off, and remove it. A server that is off gives the agent no tools.',
  help_overview:
    'Disabling the extension keeps your saved MCP servers in Settings. Removing a server deletes its OAuth grant.',
  listing_first_run: 'Add an MCP server',
  page_connections_title: 'Connections',
  action_add: 'Add MCP server',
  action_test: 'Test connection',
  action_enable: 'Enable',
  action_disable: 'Disable',
  action_remove: 'Remove',
  tool_probe_title: 'Test MCP server connection',
  tool_invoke_title: 'Call managed MCP tool',
  perm_connections_manage_reason:
    'List, add, enable, disable, test, and remove your MCP servers.',
  perm_sessions_read_reason: 'Refresh connection status for open sessions.',
  perm_network_connect_reason:
    'Probe saved servers that pass the address guard and organization allowlist.',
  setting_allowed_hosts_label: 'Allowed server hosts',
  setting_allowed_hosts_help:
    'Comma-separated host patterns (e.g. mcp.example.com, *.example.com). Empty uses the Rox address guard only.',
  setting_confirm_before_enable_label: 'Confirm before enabling a server',
  form_name_label: 'Server name',
  form_url_label: 'Server URL',
  status_enabled: 'Enabled',
  status_disabled: 'Disabled',
  test_ok: 'Connected. Tools: {{count}}',
  test_failed: 'Could not connect: {{reason}}',
  ui_empty: 'No custom MCP servers added yet.',
  ui_server_added: 'Added server {{name}}.',
  error_host_not_allowed: 'Your organization does not allow this address.',
  error_name_taken: 'A server with this name already exists.',
  error_conflict: 'The list changed. Review it and try again.',
  error_invalid_draft: 'Check the server name, URL, and headers.',
  confirm_enable:
    'This server will receive requests made by your agents. Switch it on?',
  diag_missing_permission:
    'Grant connections.manage permission to manage MCP servers.',
};
