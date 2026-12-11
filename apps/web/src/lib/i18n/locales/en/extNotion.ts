// Namespace `extNotion`: package `rox.ext.notion`.
export default {
  card_name: 'Notion',
  card_summary: 'Attach Notion pages and read their blocks in chat.',
  card_description:
    "Uses your Notion account through Notion's official MCP server. Attach a page, then ask about its blocks. Rox reads only pages you attached and stores no page content.",
  help_overview:
    'To copy Notion pages into Rox documents, use Import in Settings -> Integrations.',
  listing_first_run: 'Attach a Notion page',
  action_attach_page: 'Attach Notion page',
  action_open_in_notion: 'Open in Notion',
  action_remove: 'Remove',
  tool_read_block_title: 'Read Notion block',
  page_settings_title: 'Notion',
  settings_attached_pages: 'Attached pages',
  ui_no_attached_pages: 'No Notion pages attached yet.',
  perm_connections_use_reason:
    'Call Notion through the official MCP connection you authorised.',
  perm_sessions_read_reason:
    'Drop cached session handles when a session closes.',
  perm_network_connect_reason:
    "Reach Notion's hosted MCP endpoint at mcp.notion.com.",
  setting_max_block_bytes_label: 'Maximum block size (bytes)',
  setting_max_block_bytes_help:
    'Upper bound on text returned for a single block read (1024 to 65536).',
  error_not_connected:
    'Notion is not connected. Connect it in Settings -> Integrations.',
  error_consent_revoked: 'Access to Notion was revoked for this extension.',
  error_page_not_found:
    'This page was not found or is not shared with your connection.',
  error_page_not_attached: 'Attach the page before reading it.',
  error_block_too_large: 'This block is larger than the limit.',
  error_upstream_unavailable: 'Notion MCP server is currently unavailable.',
};
